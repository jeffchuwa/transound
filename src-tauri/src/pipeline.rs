//! The processing queue: prepare → transcribe → optimize → summaries.
//!
//! Jobs run one project at a time; inside a job, chunks / windows / languages run in parallel.
use crate::audio;
use crate::error::{AppError, Result};
use crate::library::{optimized_file, summary_file, Segment, StepState, TranscriptData, TranscriptInfo, Usage, VersionInfo};
use crate::prompts;
use crate::providers::{self, Ctx, SttOptions};
use crate::settings::{ProviderId, Settings};
use crate::state::AppState;
use crate::text;
use chrono::Utc;
use futures_util::{stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

const PARALLEL: usize = 3;
const OPTIMIZE_WINDOW_TOKENS: usize = 6000;
const SUMMARY_SINGLE_PASS_TOKENS: usize = 100_000;
const SUMMARY_MAP_WINDOW_TOKENS: usize = 30_000;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TranscribeReq {
    pub provider: ProviderId,
    pub model: String,
    pub language: String,
    pub diarize: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeReq {
    pub provider: ProviderId,
    pub model: String,
    pub style: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SummaryReq {
    pub provider: ProviderId,
    pub model: String,
    pub template: String,
    pub languages: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct RunRequest {
    pub transcribe: Option<TranscribeReq>,
    pub optimize: Option<OptimizeReq>,
    pub summaries: Option<SummaryReq>,
}

#[derive(Debug)]
pub struct Job {
    pub project_id: String,
    pub req: RunRequest,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StreamEvent<'a> {
    project_id: &'a str,
    target: &'a str,
    text: &'a str,
}

fn emit_meta(state: &AppState, meta: &crate::library::ProjectMeta) {
    let _ = state.app.emit("project-changed", meta);
}

fn update(state: &AppState, id: &str, f: impl FnOnce(&mut crate::library::ProjectMeta)) -> Result<()> {
    let meta = state.library.update(id, f)?;
    emit_meta(state, &meta);
    Ok(())
}

/// Check settings/keys before queuing so the run sheet can show problems immediately.
pub fn validate(settings: &Settings, meta: &crate::library::ProjectMeta, req: &RunRequest) -> Result<()> {
    if req.transcribe.is_none() && meta.transcript.is_none() && (req.optimize.is_some() || req.summaries.is_some()) {
        return Err(AppError::new("no_transcript", "Transcribe the recording first."));
    }
    if let Some(t) = &req.transcribe {
        if !t.provider.can_transcribe() {
            return Err(AppError::new("unsupported", "Claude cannot transcribe audio."));
        }
        Ctx::new(settings, t.provider)?;
        if !audio::ffmpeg_available() {
            return Err(AppError::new("ffmpeg", "The bundled ffmpeg is missing."));
        }
    }
    if let Some(o) = &req.optimize {
        Ctx::new(settings, o.provider)?;
    }
    if let Some(s) = &req.summaries {
        Ctx::new(settings, s.provider)?;
        if s.languages.is_empty() {
            return Err(AppError::new("bad_request", "Choose at least one summary language."));
        }
    }
    Ok(())
}

pub fn enqueue(state: &AppState, id: &str, req: RunRequest) -> Result<()> {
    let settings = state.settings();
    let meta = state.library.load(id)?;
    if matches!(meta.status.as_str(), "queued" | "running") {
        return Err(AppError::new("busy", "This recording is already being processed."));
    }
    validate(&settings, &meta, &req)?;
    state.cancels.lock().unwrap().insert(id.to_string(), Arc::new(AtomicBool::new(false)));
    let req_json = serde_json::to_value(&req).ok();
    update(state, id, |m| {
        m.status = "queued".into();
        m.last_run = req_json;
        if req.transcribe.is_some() {
            m.steps.prepare = StepState::with("queued");
            m.steps.transcribe = StepState::with("queued");
        }
        if req.optimize.is_some() {
            m.steps.optimize = StepState::with("queued");
        }
        if let Some(s) = &req.summaries {
            for l in &s.languages {
                m.steps.summaries.insert(l.clone(), StepState::with("queued"));
            }
        }
    })?;
    state
        .queue
        .send(Job { project_id: id.to_string(), req })
        .map_err(|e| AppError::new("internal", e.to_string()))
}

pub fn cancel(state: &AppState, id: &str) -> Result<()> {
    if let Some(flag) = state.cancels.lock().unwrap().get(id) {
        flag.store(true, Ordering::Relaxed);
    }
    let is_running = state.running.lock().unwrap().as_deref() == Some(id);
    if !is_running {
        // Still waiting in the queue: mark it now; the worker will skip it.
        update(state, id, mark_cancelled)?;
    }
    Ok(())
}

fn mark_cancelled(m: &mut crate::library::ProjectMeta) {
    m.status = "cancelled".into();
    let fix = |s: &mut StepState| {
        if matches!(s.status.as_str(), "queued" | "running") {
            s.status = "cancelled".into();
        }
    };
    fix(&mut m.steps.prepare);
    fix(&mut m.steps.transcribe);
    fix(&mut m.steps.optimize);
    m.steps.summaries.values_mut().for_each(fix);
}

/// After a restart nothing is running; mark interrupted work as cancelled.
pub fn recover_interrupted(state: &AppState) {
    for m in state.library.list() {
        if matches!(m.status.as_str(), "queued" | "running") {
            let _ = state.library.update(&m.id, mark_cancelled);
        }
    }
}

pub async fn worker(state: Arc<AppState>, mut rx: tokio::sync::mpsc::UnboundedReceiver<Job>) {
    while let Some(job) = rx.recv().await {
        let cancel = state
            .cancels
            .lock()
            .unwrap()
            .get(&job.project_id)
            .cloned()
            .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
        if cancel.load(Ordering::Relaxed) {
            continue;
        }
        *state.running.lock().unwrap() = Some(job.project_id.clone());
        let outcome = run_job(&state, &job, &cancel).await;
        *state.running.lock().unwrap() = None;
        state.cancels.lock().unwrap().remove(&job.project_id);
        let cancelled = cancel.load(Ordering::Relaxed);
        let failed = outcome.is_err() && !cancelled;
        let _ = update(&state, &job.project_id, |m| {
            if cancelled {
                mark_cancelled(m);
            } else {
                let any_error = m.steps.prepare.status == "error"
                    || m.steps.transcribe.status == "error"
                    || m.steps.optimize.status == "error"
                    || m.steps.summaries.values().any(|s| s.status == "error");
                m.status = if any_error || failed { "error" } else { "done" }.into();
            }
        });
        if !cancelled {
            notify(&state, &job.project_id, failed);
        }
    }
}

fn notify(state: &AppState, id: &str, failed: bool) {
    let settings = state.settings();
    if !settings.notify_on_finish {
        return;
    }
    let focused = state.app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    if focused {
        return;
    }
    let Ok(meta) = state.library.load(id) else { return };
    let lang = crate::i18n::resolve_ui_lang(&settings);
    let failed = failed || meta.status == "error";
    use tauri_plugin_notification::NotificationExt;
    let _ = state
        .app
        .notification()
        .builder()
        .title(crate::i18n::t(lang, if failed { "failed_title" } else { "done_title" }))
        .body(&meta.title)
        .show();
}

async fn run_job(state: &Arc<AppState>, job: &Job, cancel: &Arc<AtomicBool>) -> Result<()> {
    let id = job.project_id.as_str();
    update(state, id, |m| m.status = "running".into())?;

    if let Some(t) = &job.req.transcribe {
        let r = async {
            step_prepare(state, id, cancel).await?;
            step_transcribe(state, id, t, cancel).await
        }
        .await;
        if let Err(e) = r {
            // Without a transcript nothing else can run.
            update(state, id, |m| {
                for s in [&mut m.steps.prepare, &mut m.steps.transcribe, &mut m.steps.optimize] {
                    if s.status == "queued" {
                        s.status = "skipped".into();
                    }
                }
                for s in m.steps.summaries.values_mut() {
                    if s.status == "queued" {
                        s.status = "skipped".into();
                    }
                }
            })?;
            return Err(e);
        }
    }
    let mut result = Ok(());
    if let Some(o) = &job.req.optimize {
        if let Err(e) = step_optimize(state, id, o, cancel).await {
            if e.code == "cancelled" {
                return Err(e);
            }
            result = Err(e); // summaries can still use the original transcript
        }
    }
    if let Some(s) = &job.req.summaries {
        step_summaries(state, id, s, cancel).await?;
    }
    result
}

/// Record a step failure in meta and pass the error on.
fn fail_step(state: &AppState, id: &str, which: &str, e: AppError) -> AppError {
    let status = if e.code == "cancelled" { "cancelled" } else { "error" };
    let info = e.info();
    let _ = update(state, id, |m| {
        let s = match which {
            "prepare" => &mut m.steps.prepare,
            "transcribe" => &mut m.steps.transcribe,
            "optimize" => &mut m.steps.optimize,
            lang => m.steps.summaries.entry(lang.to_string()).or_default(),
        };
        s.status = status.into();
        s.error = (status == "error").then_some(info);
    });
    e
}

/// Throttled progress updates (meta.json is rewritten on each).
struct Progress<'a> {
    state: &'a AppState,
    id: &'a str,
    which: &'static str,
    last: Mutex<Instant>,
}

impl<'a> Progress<'a> {
    fn new(state: &'a AppState, id: &'a str, which: &'static str) -> Self {
        Progress { state, id, which, last: Mutex::new(Instant::now() - Duration::from_secs(1)) }
    }
    fn set(&self, p: f32, detail: Option<String>) {
        {
            let mut last = self.last.lock().unwrap();
            if last.elapsed() < Duration::from_millis(400) && p < 1.0 {
                return;
            }
            *last = Instant::now();
        }
        let which = self.which;
        let _ = update(self.state, self.id, |m| {
            let s = match which {
                "prepare" => &mut m.steps.prepare,
                "transcribe" => &mut m.steps.transcribe,
                _ => &mut m.steps.optimize,
            };
            s.progress = p;
            if detail.is_some() {
                s.detail = detail;
            }
        });
    }
}

async fn step_prepare(state: &AppState, id: &str, cancel: &AtomicBool) -> Result<()> {
    let lib = &state.library;
    let m4a = lib.file(id, "audio.m4a")?;
    let energy_path = lib.file(id, "energy.bin")?;
    let meta = lib.load(id)?;
    if m4a.exists() && energy_path.exists() && meta.duration_sec.is_some() {
        return update(state, id, |m| m.steps.prepare = StepState { status: "done".into(), progress: 1.0, ..Default::default() });
    }
    update(state, id, |m| m.steps.prepare = StepState::with("running"))?;
    let src = std::path::PathBuf::from(&meta.source_path);
    if !src.exists() {
        return Err(fail_step(state, id, "prepare", AppError::new("source_missing", meta.source_path.clone())));
    }
    let progress = Progress::new(state, id, "prepare");
    let prepared = match audio::prepare(&src, &m4a, cancel, |p| progress.set(p, None)).await {
        Ok(p) => p,
        Err(e) => return Err(fail_step(state, id, "prepare", e)),
    };
    if prepared.duration < 0.5 {
        return Err(fail_step(state, id, "prepare", AppError::new("no_audio", "The recording is empty.")));
    }
    audio::save_energy(&energy_path, &prepared.energy)?;
    update(state, id, |m| {
        m.duration_sec = Some(prepared.duration);
        m.steps.prepare = StepState { status: "done".into(), progress: 1.0, ..Default::default() };
    })
}

fn language_label(code: &str) -> String {
    match code {
        "zh" => "Chinese (Mandarin)".into(),
        "en" => "English".into(),
        "ja" => "Japanese".into(),
        "ko" => "Korean".into(),
        "yue" => "Cantonese".into(),
        other => other.to_string(),
    }
}

async fn step_transcribe(state: &AppState, id: &str, t: &TranscribeReq, cancel: &AtomicBool) -> Result<()> {
    let r = transcribe_inner(state, id, t, cancel).await;
    let _ = std::fs::remove_dir_all(state.library.file(id, "chunks")?);
    r.map_err(|e| fail_step(state, id, "transcribe", e))
}

async fn transcribe_inner(state: &AppState, id: &str, t: &TranscribeReq, cancel: &AtomicBool) -> Result<()> {
    let settings = state.settings();
    let lib = &state.library;
    update(state, id, |m| m.steps.transcribe = StepState::with("running"))?;
    let ctx = Ctx::new(&settings, t.provider)?;
    let meta = lib.load(id)?;
    let duration = meta.duration_sec.unwrap_or(0.0);
    let energy = audio::load_energy(&lib.file(id, "energy.bin")?).unwrap_or_default();
    let plan = audio::plan_chunks(&energy, duration, providers::chunk_seconds(t.provider), 60.0);
    let fmt = providers::chunk_format(t.provider);
    let m4a = lib.file(id, "audio.m4a")?;
    let chunk_dir = lib.file(id, "chunks")?;
    std::fs::create_dir_all(&chunk_dir)?;

    let model = if t.provider == ProviderId::Openai && t.diarize && !t.model.contains("diarize") {
        "gpt-4o-transcribe-diarize".to_string()
    } else {
        t.model.clone()
    };
    let language = (t.language != "auto" && !t.language.is_empty()).then(|| t.language.clone());
    let gemini_prompt = prompts::render(
        &prompts::get(&settings, "transcribe.gemini"),
        &[
            ("language_hint", &language.as_ref().map(|l| format!("\nThe main spoken language is {}.", language_label(l))).unwrap_or_default()),
            ("speaker_rule", if t.diarize { "- \"speaker\": a consistent label such as \"Speaker 1\", \"Speaker 2\" for each distinct voice,\n" } else { "" }),
            ("glossary", &prompts::glossary_or_none(&settings)),
        ],
    );
    let opts = SttOptions { language: language.clone(), diarize: t.diarize, glossary: settings.glossary.clone(), gemini_prompt };

    let total = plan.len();
    let progress = Progress::new(state, id, "transcribe");
    progress.set(0.02, Some(format!("0/{total}")));
    let (ctx, opts, model, m4a, chunk_dir) = (&ctx, &opts, &model, &m4a, &chunk_dir);
    let mut tasks = stream::iter(plan.iter().copied().enumerate())
        .map(|(i, (start, end))| async move {
            let path = chunk_dir.join(format!("chunk{i:03}.{}", fmt.ext()));
            audio::cut_chunk(m4a, start, end, &path, fmt).await?;
            let r = providers::retry(cancel, || providers::transcribe(ctx, model, &path, end - start, opts)).await;
            let _ = std::fs::remove_file(&path);
            r.map(|r| (i, start, end, r))
        })
        .buffer_unordered(PARALLEL);

    let mut results = Vec::with_capacity(total);
    while let Some(r) = tasks.next().await {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::cancelled());
        }
        results.push(r?);
        progress.set(results.len() as f32 / total as f32 * 0.98, Some(format!("{}/{total}", results.len())));
    }
    drop(tasks);
    results.sort_by_key(|r| r.0);

    let fine = results.iter().all(|r| r.3.fine);
    let speakers = results.iter().any(|r| r.3.speakers);
    let mut segments: Vec<Segment> = Vec::new();
    let (mut tin, mut tout) = (0u64, 0u64);
    for (_, start, end, r) in &results {
        tin += r.input_tokens;
        tout += r.output_tokens;
        for s in &r.segments {
            let (s0, s1) = if r.fine { (start + s.start, start + s.end) } else { (*start, *end) };
            segments.push(Segment { start: s0, end: s1.min(*end).max(s0), speaker: s.speaker.clone(), text: s.text.clone() });
        }
    }
    if segments.is_empty() {
        return Err(AppError::new("empty", "No speech was recognized in this recording."));
    }
    lib.write_text(id, "transcript.json", &serde_json::to_string_pretty(&TranscriptData { segments: segments.clone() })?)?;
    lib.write_text(id, "transcript.md", &text::render_transcript(&segments))?;
    let provider = t.provider.as_str().to_string();
    update(state, id, |m| {
        m.transcript = Some(TranscriptInfo {
            provider: provider.clone(),
            model: model.clone(),
            language: t.language.clone(),
            fine_timestamps: fine,
            speakers,
            created_at: Utc::now(),
            edited: false,
        });
        m.usage.push(Usage { step: "transcribe".into(), provider, model: model.clone(), audio_sec: duration, input_tokens: tin, output_tokens: tout, at: Utc::now() });
        m.steps.transcribe = StepState { status: "done".into(), progress: 1.0, ..Default::default() };
    })
}

/// Collects streamed text from parallel parts and emits the joined text, throttled.
struct StreamSink {
    app: tauri::AppHandle,
    project_id: String,
    target: String,
    parts: Mutex<Vec<String>>,
    last: Mutex<Instant>,
}

impl StreamSink {
    fn new(state: &AppState, id: &str, target: String, n: usize) -> Arc<Self> {
        Arc::new(StreamSink {
            app: state.app.clone(),
            project_id: id.to_string(),
            target,
            parts: Mutex::new(vec![String::new(); n]),
            last: Mutex::new(Instant::now()),
        })
    }
    fn push(&self, i: usize, delta: &str) {
        self.parts.lock().unwrap()[i].push_str(delta);
        let mut last = self.last.lock().unwrap();
        if last.elapsed() >= Duration::from_millis(120) {
            *last = Instant::now();
            drop(last);
            self.flush();
        }
    }
    fn set(&self, i: usize, text: String) {
        self.parts.lock().unwrap()[i] = text;
        self.flush();
    }
    fn joined(&self) -> String {
        self.parts.lock().unwrap().iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>().join("\n\n")
    }
    fn flush(&self) {
        let text = self.joined();
        let _ = self.app.emit("stream", StreamEvent { project_id: &self.project_id, target: &self.target, text: &text });
    }
}

async fn step_optimize(state: &AppState, id: &str, o: &OptimizeReq, cancel: &AtomicBool) -> Result<()> {
    optimize_inner(state, id, o, cancel).await.map_err(|e| fail_step(state, id, "optimize", e))
}

async fn optimize_inner(state: &AppState, id: &str, o: &OptimizeReq, cancel: &AtomicBool) -> Result<()> {
    let settings = state.settings();
    update(state, id, |m| m.steps.optimize = StepState::with("running"))?;
    let ctx = Ctx::new(&settings, o.provider)?;
    let source = state.library.read_text(id, "transcript.md").filter(|t| !t.trim().is_empty())
        .ok_or_else(|| AppError::new("no_transcript", "There is no transcript to optimize."))?;
    let windows = text::split_windows(&source, OPTIMIZE_WINDOW_TOKENS);
    let total = windows.len();
    let style = prompts::style_instructions(&settings, &o.style);
    let glossary = prompts::glossary_or_none(&settings);
    let system_tpl = prompts::get(&settings, "optimize.system");
    let sink = StreamSink::new(state, id, "optimized".into(), total);
    let progress = Progress::new(state, id, "optimize");
    progress.set(0.02, Some(format!("0/{total}")));

    let (ctx, windows_ref) = (&ctx, &windows);
    let mut tasks = stream::iter(0..total)
        .map(|i| {
            let sink = sink.clone();
            let system = prompts::render(&system_tpl, &[
                ("part", &(i + 1).to_string()),
                ("total", &total.to_string()),
                ("style", &style),
                ("glossary", &glossary),
            ]);
            let user = if i == 0 {
                windows_ref[0].clone()
            } else {
                prompts::render(prompts::OPTIMIZE_CONTEXT, &[("previous", &text::tail_chars(&windows_ref[i - 1], 300))]) + &windows_ref[i]
            };
            let model = o.model.clone();
            async move {
                let mut on = |d: &str| sink.push(i, d);
                let r = providers::chat(ctx, &model, &system, &user, cancel, &mut on).await?;
                sink.set(i, r.text.trim().to_string());
                Ok::<_, AppError>(r)
            }
        })
        .buffer_unordered(PARALLEL);

    let (mut tin, mut tout, mut done) = (0u64, 0u64, 0usize);
    while let Some(r) = tasks.next().await {
        let r = r?;
        tin += r.input_tokens;
        tout += r.output_tokens;
        done += 1;
        progress.set(done as f32 / total as f32 * 0.98, Some(format!("{done}/{total}")));
    }
    drop(tasks);
    let final_text = sink.joined() + "\n";
    let meta = state.library.load(id)?;
    let n = meta.optimized.next_n();
    state.library.write_text(id, &optimized_file(n), &final_text)?;
    let provider = o.provider.as_str().to_string();
    update(state, id, |m| {
        m.optimized.versions.push(VersionInfo { n, provider: provider.clone(), model: o.model.clone(), variant: o.style.clone(), created_at: Utc::now(), edited: false });
        m.optimized.current = Some(n);
        m.usage.push(Usage { step: "optimize".into(), provider, model: o.model.clone(), audio_sec: 0.0, input_tokens: tin, output_tokens: tout, at: Utc::now() });
        m.steps.optimize = StepState { status: "done".into(), progress: 1.0, ..Default::default() };
    })
}

async fn step_summaries(state: &AppState, id: &str, s: &SummaryReq, cancel: &AtomicBool) -> Result<()> {
    let settings = state.settings();
    let meta = state.library.load(id)?;
    let Some(source) = state.library.best_text(&meta) else {
        let e = AppError::new("no_transcript", "There is no transcript to summarize.");
        for l in &s.languages {
            fail_step(state, id, l, e.clone());
        }
        return Err(e);
    };
    let ctx = match Ctx::new(&settings, s.provider) {
        Ok(c) => c,
        Err(e) => {
            for l in &s.languages {
                fail_step(state, id, l, e.clone());
            }
            return Err(e);
        }
    };
    let (ctx, source, settings_ref) = (&ctx, &source, &settings);
    let mut tasks = stream::iter(s.languages.clone())
        .map(|lang| async move {
            let r = summarize_one(state, id, ctx, settings_ref, s, &lang, source, cancel).await;
            (lang, r)
        })
        .buffer_unordered(PARALLEL);
    let mut first_err = None;
    while let Some((lang, r)) = tasks.next().await {
        if let Err(e) = r {
            let e = fail_step(state, id, &lang, e);
            if e.code == "cancelled" {
                return Err(e);
            }
            first_err.get_or_insert(e);
        }
    }
    first_err.map_or(Ok(()), Err)
}

#[allow(clippy::too_many_arguments)]
async fn summarize_one(
    state: &AppState,
    id: &str,
    ctx: &Ctx,
    settings: &Settings,
    s: &SummaryReq,
    lang: &str,
    source: &str,
    cancel: &AtomicBool,
) -> Result<()> {
    let lang_owned = lang.to_string();
    update(state, id, |m| {
        m.steps.summaries.insert(lang_owned, StepState { status: "running".into(), progress: 0.05, ..Default::default() });
    })?;
    let language = prompts::language_name(lang);
    let system = prompts::render(&prompts::get(settings, "summary.system"), &[
        ("language", &language),
        ("template", &prompts::template_instructions(settings, &s.template)),
        ("glossary", &prompts::glossary_or_none(settings)),
    ]);
    let sink = StreamSink::new(state, id, format!("summary:{lang}"), 1);
    let (mut tin, mut tout) = (0u64, 0u64);

    let user = if text::estimate_tokens(source) <= SUMMARY_SINGLE_PASS_TOKENS {
        source.to_string()
    } else {
        // Map-reduce for very long transcripts: notes per part, then summarize the notes.
        let parts = text::split_windows(source, SUMMARY_MAP_WINDOW_TOKENS);
        let total = parts.len();
        let mut notes = Vec::with_capacity(total);
        for (i, part) in parts.iter().enumerate() {
            let map_system = prompts::render(&prompts::get(settings, "summary.map"), &[
                ("part", &(i + 1).to_string()),
                ("total", &total.to_string()),
                ("language", &language),
            ]);
            let r = providers::chat(ctx, &s.model, &map_system, part, cancel, &mut |_| {}).await?;
            tin += r.input_tokens;
            tout += r.output_tokens;
            notes.push(r.text);
            let p = (i + 1) as f32 / (total + 1) as f32;
            let lang_owned = lang.to_string();
            let _ = update(state, id, |m| {
                m.steps.summaries.entry(lang_owned).or_default().progress = p;
            });
        }
        prompts::SUMMARY_REDUCE_INTRO.to_string() + &notes.join("\n\n---\n\n")
    };

    let sink2 = sink.clone();
    let mut on = move |d: &str| sink2.push(0, d);
    let r = providers::chat(ctx, &s.model, &system, &user, cancel, &mut on).await?;
    tin += r.input_tokens;
    tout += r.output_tokens;
    sink.set(0, r.text.trim().to_string());

    let meta = state.library.load(id)?;
    let n = meta.summaries.get(lang).map(|v| v.next_n()).unwrap_or(1);
    state.library.write_text(id, &summary_file(lang, n), &(r.text.trim().to_string() + "\n"))?;
    let provider = s.provider.as_str().to_string();
    let lang_owned = lang.to_string();
    update(state, id, |m| {
        let v = m.summaries.entry(lang_owned.clone()).or_default();
        v.versions.push(VersionInfo { n, provider: provider.clone(), model: s.model.clone(), variant: s.template.clone(), created_at: Utc::now(), edited: false });
        v.current = Some(n);
        m.usage.push(Usage { step: format!("summary:{lang_owned}"), provider, model: s.model.clone(), audio_sec: 0.0, input_tokens: tin, output_tokens: tout, at: Utc::now() });
        m.steps.summaries.insert(lang_owned, StepState { status: "done".into(), progress: 1.0, ..Default::default() });
    })
}
