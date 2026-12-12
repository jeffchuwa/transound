//! Commands the web UI calls through `invoke`.
use crate::error::{AppError, Result};
use crate::library::{optimized_file, summary_file, ProjectMeta};
use crate::pipeline::{self, RunRequest};
use crate::providers::{self, Ctx, ModelKind};
use crate::settings::{ProviderId, Settings};
use crate::state::AppState;
use crate::{audio, export, i18n, menu, prompts, secrets};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use tauri::Emitter;
use std::sync::Arc;
use tauri::{AppHandle, State};

type S<'a> = State<'a, Arc<AppState>>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    settings: Settings,
    system_lang: String,
    version: String,
    keys: BTreeMap<String, bool>,
    ffmpeg: bool,
    library_dir: String,
}

fn key_status() -> BTreeMap<String, bool> {
    ProviderId::ALL.iter().map(|p| (p.as_str().to_string(), secrets::has(*p))).collect()
}

#[tauri::command]
pub fn bootstrap(state: S, app: AppHandle) -> Bootstrap {
    Bootstrap {
        settings: state.settings(),
        system_lang: i18n::system_lang().into(),
        version: app.package_info().version.to_string(),
        keys: key_status(),
        ffmpeg: audio::ffmpeg_available(),
        library_dir: state.library.root().to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub fn save_settings(state: S, app: AppHandle, settings: Settings) -> Result<()> {
    let old_lang = i18n::resolve_ui_lang(&state.settings());
    settings.save(&state.settings_path())?;
    let new_lang = i18n::resolve_ui_lang(&settings);
    *state.settings.write().unwrap() = settings;
    if old_lang != new_lang {
        app.set_menu(menu::build(&app, new_lang)?)?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_api_key(provider: ProviderId, key: String) -> Result<BTreeMap<String, bool>> {
    secrets::set(provider, &key)?;
    Ok(key_status())
}

#[tauri::command]
pub async fn list_models(state: S<'_>, provider: ProviderId, kind: ModelKind) -> Result<Vec<String>> {
    let ctx = Ctx::new(&state.settings(), provider)?;
    providers::list_models(&ctx, kind).await
}

#[tauri::command]
pub fn list_projects(state: S) -> Vec<ProjectMeta> {
    state.library.list()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectData {
    meta: ProjectMeta,
    transcript: Option<String>,
    optimized: Option<String>,
    summaries: BTreeMap<String, String>,
    audio_path: Option<String>,
}

#[tauri::command]
pub fn get_project(state: S, id: String) -> Result<ProjectData> {
    let lib = &state.library;
    let meta = lib.load(&id)?;
    let summaries = meta
        .summaries
        .keys()
        .filter_map(|l| export::artifact_text(lib, &meta, "summary", Some(l)).map(|t| (l.clone(), t)))
        .collect();
    let audio = lib.file(&id, "audio.m4a")?;
    Ok(ProjectData {
        transcript: export::artifact_text(lib, &meta, "transcript", None),
        optimized: export::artifact_text(lib, &meta, "optimized", None),
        summaries,
        audio_path: audio.exists().then(|| audio.to_string_lossy().into_owned()),
        meta,
    })
}

#[tauri::command]
pub fn import_files(state: S, paths: Vec<String>) -> Result<Vec<ProjectMeta>> {
    let mut out = Vec::new();
    let mut last_err = None;
    for p in paths {
        let path = PathBuf::from(&p);
        if path.is_dir() {
            continue;
        }
        match state.library.create(&path) {
            Ok(m) => {
                let _ = state.app.emit("project-changed", &m);
                out.push(m);
            }
            Err(e) => last_err = Some(e),
        }
    }
    match (out.is_empty(), last_err) {
        (true, Some(e)) => Err(e),
        _ => Ok(out),
    }
}

#[tauri::command]
pub fn run_project(state: S, id: String, req: RunRequest) -> Result<()> {
    pipeline::enqueue(&state, &id, req)
}

#[tauri::command]
pub fn cancel_project(state: S, id: String) -> Result<()> {
    pipeline::cancel(&state, &id)
}

#[tauri::command]
pub fn delete_project(state: S, id: String) -> Result<()> {
    let meta = state.library.load(&id)?;
    if matches!(meta.status.as_str(), "queued" | "running") {
        return Err(AppError::new("busy", "Cancel processing before deleting."));
    }
    state.library.delete(&id)
}

#[tauri::command]
pub fn rename_project(state: S, id: String, title: String) -> Result<ProjectMeta> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return state.library.load(&id);
    }
    state.library.update(&id, |m| m.title = title)
}

/// Save the user's edits to the current version of an artifact.
#[tauri::command]
pub fn save_text(state: S, id: String, kind: String, lang: Option<String>, text: String) -> Result<ProjectMeta> {
    let lib = &state.library;
    let meta = lib.load(&id)?;
    match kind.as_str() {
        "transcript" => {
            lib.write_text(&id, "transcript.md", &text)?;
            lib.update(&id, |m| {
                if let Some(t) = m.transcript.as_mut() {
                    t.edited = true;
                }
            })
        }
        "optimized" => {
            let n = meta.optimized.current.ok_or_else(|| AppError::new("not_found", "No optimized version"))?;
            lib.write_text(&id, &optimized_file(n), &text)?;
            lib.update(&id, |m| {
                if let Some(v) = m.optimized.versions.iter_mut().find(|v| v.n == n) {
                    v.edited = true;
                }
            })
        }
        "summary" => {
            let lang = lang.ok_or_else(|| AppError::new("bad_request", "Missing language"))?;
            let n = meta.summaries.get(&lang).and_then(|v| v.current).ok_or_else(|| AppError::new("not_found", "No summary"))?;
            lib.write_text(&id, &summary_file(&lang, n), &text)?;
            lib.update(&id, |m| {
                if let Some(v) = m.summaries.get_mut(&lang).and_then(|a| a.versions.iter_mut().find(|v| v.n == n)) {
                    v.edited = true;
                }
            })
        }
        _ => Err(AppError::new("bad_request", "Unknown kind")),
    }
}

#[tauri::command]
pub fn set_version(state: S, id: String, kind: String, lang: Option<String>, n: u32) -> Result<ProjectMeta> {
    state.library.update(&id, |m| match kind.as_str() {
        "optimized" if m.optimized.versions.iter().any(|v| v.n == n) => m.optimized.current = Some(n),
        "summary" => {
            if let Some(a) = lang.and_then(|l| m.summaries.get_mut(&l)) {
                if a.versions.iter().any(|v| v.n == n) {
                    a.current = Some(n);
                }
            }
        }
        _ => {}
    })
}

#[tauri::command]
pub fn remove_summary(state: S, id: String, lang: String) -> Result<ProjectMeta> {
    let meta = state.library.load(&id)?;
    if let Some(a) = meta.summaries.get(&lang) {
        for v in &a.versions {
            let _ = std::fs::remove_file(state.library.file(&id, &summary_file(&lang, v.n))?);
        }
    }
    state.library.update(&id, |m| {
        m.summaries.remove(&lang);
        m.steps.summaries.remove(&lang);
    })
}

#[tauri::command]
pub fn export_file(state: S, id: String, kind: String, lang: Option<String>, format: String, path: String) -> Result<()> {
    let meta = state.library.load(&id)?;
    export::export_file(&state.library, &meta, &kind, lang.as_deref(), &format, &PathBuf::from(path))
}

#[tauri::command]
pub fn export_bundle(state: S, id: String, dir: String) -> Result<String> {
    let meta = state.library.load(&id)?;
    Ok(export::export_bundle(&state.library, &meta, &PathBuf::from(dir))?.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn reveal_path(app: AppHandle, path: String) -> Result<()> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().reveal_item_in_dir(path).map_err(|e| AppError::new("internal", e.to_string()))
}

#[tauri::command]
pub fn project_dir(state: S, id: String) -> Result<String> {
    Ok(state.library.dir(&id)?.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn builtin_prompts() -> Vec<prompts::PromptDef> {
    prompts::builtins()
}

/// Called once by the UI after it subscribed to events; returns files opened before that.
#[tauri::command]
pub fn ui_ready(queue: tauri::State<'_, std::sync::Mutex<crate::state::OpenQueue>>) -> Vec<String> {
    let mut q = queue.lock().unwrap();
    q.ui_ready = true;
    std::mem::take(&mut q.paths)
}

#[tauri::command]
pub fn print_page(window: tauri::WebviewWindow) -> Result<()> {
    window.print().map_err(Into::into)
}
