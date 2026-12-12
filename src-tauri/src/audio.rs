//! Audio preparation with the bundled ffmpeg sidecar.
//!
//! One ffmpeg pass produces both a compact playback/upload copy (mono 16 kHz AAC)
//! and a raw PCM stream we analyse for loudness, so chunks can be cut at silences.
use crate::error::{AppError, Result};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

pub const SAMPLE_RATE: usize = 16_000;
/// Loudness frames per second.
pub const FPS: usize = 10;
const FRAME: usize = SAMPLE_RATE / FPS;

pub fn ffmpeg_path() -> PathBuf {
    // Bundled app: Contents/MacOS/ffmpeg. `tauri dev` copies sidecars next to the binary too.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("ffmpeg");
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("binaries/ffmpeg-aarch64-apple-darwin")
}

pub fn ffmpeg_available() -> bool {
    ffmpeg_path().exists()
}

#[derive(Debug, Clone)]
pub struct Prepared {
    pub duration: f64,
    pub energy: Vec<f32>,
}

fn parse_hms(s: &str) -> Option<f64> {
    let mut parts = s.trim().split(':');
    let h: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let sec: f64 = parts.next()?.parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

static DURATION_RE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"Duration: (\d+:\d+:\d+(?:\.\d+)?)").unwrap());

/// Convert `src` into `out_m4a` and measure loudness. Calls `progress` with 0..1.
pub async fn prepare(
    src: &Path,
    out_m4a: &Path,
    cancel: &AtomicBool,
    progress: impl Fn(f32) + Send + Sync,
) -> Result<Prepared> {
    let tmp_out = out_m4a.with_extension("partial.m4a");
    let mut child = Command::new(ffmpeg_path())
        .args(["-hide_banner", "-nostdin", "-y", "-loglevel", "info", "-nostats", "-progress", "pipe:2", "-i"])
        .arg(src)
        .args(["-vn", "-map", "0:a:0", "-ac", "1", "-ar", "16000", "-c:a", "aac", "-b:a", "48k", "-movflags", "+faststart", "-f", "mp4"])
        .arg(&tmp_out)
        .args(["-vn", "-map", "0:a:0", "-ac", "1", "-ar", "16000", "-f", "s16le", "-acodec", "pcm_s16le", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| AppError::new("ffmpeg", format!("Could not start ffmpeg: {e}")))?;

    let mut stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let total = std::sync::Arc::new(std::sync::Mutex::new(None::<f64>));
    let done_sec = std::sync::Arc::new(std::sync::Mutex::new(0f64));
    let log_tail = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let (t2, d2, l2) = (total.clone(), done_sec.clone(), log_tail.clone());
    let stderr_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(c) = DURATION_RE.captures(&line) {
                let mut t = t2.lock().unwrap();
                if t.is_none() {
                    *t = parse_hms(&c[1]);
                }
            } else if let Some(v) = line.strip_prefix("out_time_us=") {
                if let Ok(us) = v.trim().parse::<f64>() {
                    *d2.lock().unwrap() = us / 1e6;
                }
            } else if !line.contains('=') || line.contains("Error") || line.contains("error") {
                let mut l = l2.lock().unwrap();
                l.push(line);
                if l.len() > 30 {
                    l.remove(0);
                }
            }
        }
    });

    let mut energy: Vec<f32> = Vec::new();
    let mut acc_sq = 0f64;
    let mut acc_n = 0usize;
    let mut samples: u64 = 0;
    let mut buf = vec![0u8; 64 * 1024];
    let mut carry: Option<u8> = None;
    let mut last_report = std::time::Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill().await;
            let _ = std::fs::remove_file(&tmp_out);
            return Err(AppError::cancelled());
        }
        let n = stdout.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let mut i = 0;
        let mut push = |lo: u8, hi: u8| {
            let s = i16::from_le_bytes([lo, hi]) as f64 / 32768.0;
            acc_sq += s * s;
            acc_n += 1;
            if acc_n == FRAME {
                energy.push((acc_sq / FRAME as f64).sqrt() as f32);
                acc_sq = 0.0;
                acc_n = 0;
            }
        };
        if let Some(lo) = carry.take() {
            push(lo, buf[0]);
            samples += 1;
            i = 1;
        }
        while i + 1 < n {
            push(buf[i], buf[i + 1]);
            samples += 1;
            i += 2;
        }
        if i < n {
            carry = Some(buf[i]);
        }
        if last_report.elapsed().as_millis() > 250 {
            last_report = std::time::Instant::now();
            let t = *total.lock().unwrap();
            if let Some(t) = t.filter(|t| *t > 0.0) {
                let d = (samples as f64 / SAMPLE_RATE as f64).max(*done_sec.lock().unwrap());
                progress((d / t).min(0.99) as f32);
            }
        }
    }
    if acc_n > 0 {
        energy.push((acc_sq / acc_n as f64).sqrt() as f32);
    }
    let status = child.wait().await?;
    let _ = stderr_task.await;
    if !status.success() || samples == 0 {
        let _ = std::fs::remove_file(&tmp_out);
        let tail = log_tail.lock().unwrap().join("\n");
        let code = if tail.contains("matches no streams") || tail.contains("does not contain any stream") {
            "no_audio"
        } else {
            "unsupported_audio"
        };
        return Err(AppError::new(code, crate::secrets::redact(&tail)));
    }
    std::fs::rename(&tmp_out, out_m4a)?;
    progress(1.0);
    Ok(Prepared { duration: samples as f64 / SAMPLE_RATE as f64, energy })
}

pub fn save_energy(path: &Path, energy: &[f32]) -> Result<()> {
    let bytes: Vec<u8> = energy.iter().flat_map(|f| f.to_le_bytes()).collect();
    crate::library::write_atomic(path, &bytes)
}

pub fn load_energy(path: &Path) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    Some(bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// Split `[0, duration]` into chunks of about `target` seconds, moving each cut to the
/// quietest moment within `±window` seconds of the target so no word is cut in half.
pub fn plan_chunks(energy: &[f32], duration: f64, target: f64, window: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    if duration <= 0.0 {
        return out;
    }
    // Smooth over 0.5 s so a single quiet frame inside a word doesn't win.
    let k = 5usize;
    let smooth: Vec<f32> = (0..energy.len())
        .map(|i| {
            let lo = i.saturating_sub(k / 2);
            let hi = (i + k / 2 + 1).min(energy.len());
            energy[lo..hi].iter().sum::<f32>() / (hi - lo) as f32
        })
        .collect();
    let mut pos = 0.0;
    while duration - pos > target * 1.2 {
        let goal = pos + target;
        let lo = ((goal - window).max(pos + target * 0.5) * FPS as f64) as usize;
        let hi = (((goal + window).min(duration - 5.0)) * FPS as f64) as usize;
        let cut = if lo < hi && hi <= smooth.len() {
            let (best, _) = smooth[lo..hi]
                .iter()
                .enumerate()
                // Prefer the quietest frame; on ties prefer the one closest to the goal.
                .min_by(|(ia, a), (ib, b)| {
                    a.partial_cmp(b).unwrap().then_with(|| {
                        let da = ((lo + ia) as f64 / FPS as f64 - goal).abs();
                        let db = ((lo + ib) as f64 / FPS as f64 - goal).abs();
                        da.partial_cmp(&db).unwrap()
                    })
                })
                .unwrap();
            (lo + best) as f64 / FPS as f64
        } else {
            goal
        };
        out.push((pos, cut));
        pos = cut;
    }
    out.push((pos, duration));
    out
}

#[derive(Clone, Copy, Debug)]
pub enum ChunkFormat {
    /// AAC in an MP4 container (.m4a): OpenAI and most OpenAI-compatible servers.
    M4a,
    /// Raw AAC with ADTS headers (.aac): Gemini.
    Adts,
}

impl ChunkFormat {
    pub fn ext(&self) -> &'static str {
        match self {
            ChunkFormat::M4a => "m4a",
            ChunkFormat::Adts => "aac",
        }
    }
}

/// Cut `[start, end)` out of the prepared AAC file without re-encoding.
pub async fn cut_chunk(src: &Path, start: f64, end: f64, out: &Path, fmt: ChunkFormat) -> Result<()> {
    let mut cmd = Command::new(ffmpeg_path());
    cmd.args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-ss"])
        .arg(format!("{start:.3}"))
        .arg("-to")
        .arg(format!("{end:.3}"))
        .arg("-i")
        .arg(src)
        .args(["-map", "0:a:0", "-c", "copy"]);
    match fmt {
        ChunkFormat::M4a => cmd.args(["-f", "mp4"]),
        ChunkFormat::Adts => cmd.args(["-f", "adts"]),
    };
    let output = cmd.arg(out).stdin(Stdio::null()).output().await?;
    if !output.status.success() {
        return Err(AppError::new("ffmpeg", String::from_utf8_lossy(&output.stderr).into_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_audio_is_one_chunk() {
        let e = vec![0.1f32; 300];
        assert_eq!(plan_chunks(&e, 30.0, 600.0, 60.0), vec![(0.0, 30.0)]);
    }

    #[test]
    fn cuts_at_quietest_point_near_target() {
        // 25 minutes of "speech" with a silence at 9:30 and another at 19:50.
        let dur = 1500.0;
        let mut e = vec![0.3f32; (dur as usize) * FPS];
        for i in (570 * FPS)..(571 * FPS) {
            e[i] = 0.0;
        }
        for i in (1190 * FPS)..(1191 * FPS) {
            e[i] = 0.0;
        }
        let chunks = plan_chunks(&e, dur, 600.0, 60.0);
        assert_eq!(chunks.len(), 3);
        assert!((chunks[0].1 - 570.5).abs() < 1.0, "{chunks:?}");
        assert!((chunks[1].1 - 1190.5).abs() < 1.0, "{chunks:?}");
        assert_eq!(chunks[2].1, dur);
        // contiguous, and no chunk longer than target + window
        for w in chunks.windows(2) {
            assert_eq!(w[0].1, w[1].0);
        }
        assert!(chunks.iter().all(|(a, b)| b - a <= 660.0));
    }

    #[test]
    fn last_chunk_not_tiny() {
        let e = vec![0.2f32; 650 * FPS];
        let chunks = plan_chunks(&e, 650.0, 600.0, 60.0);
        assert_eq!(chunks.len(), 1);
    }

    #[test]
    fn parses_hms() {
        assert_eq!(parse_hms("01:02:03.5"), Some(3723.5));
    }
}

/// Runs the real bundled ffmpeg on speech generated with macOS `say`.
#[cfg(test)]
mod ffmpeg_tests {
    use super::*;

    #[tokio::test]
    async fn prepare_and_cut_real_audio() {
        if !ffmpeg_available() || !std::path::Path::new("/usr/bin/say").exists() {
            eprintln!("skipping: ffmpeg or say not available");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let aiff = dir.path().join("speech.aiff");
        let ok = std::process::Command::new("/usr/bin/say")
            .args(["-o"]).arg(&aiff)
            .arg("Hello, this is a test of Transound. [[slnc 1500]] The second sentence comes after a pause.")
            .status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            eprintln!("skipping: `say` could not synthesize speech (no voices on this machine?)");
            return;
        }
        let m4a = dir.path().join("audio.m4a");
        let progress = std::sync::Mutex::new(Vec::new());
        let p = prepare(&aiff, &m4a, &AtomicBool::new(false), |x| progress.lock().unwrap().push(x)).await.unwrap();
        assert!(p.duration > 3.0 && p.duration < 20.0, "duration {}", p.duration);
        assert_eq!(p.energy.len(), (p.duration * FPS as f64).ceil() as usize);
        assert!(m4a.exists());
        // The 1.5 s pause must show up as the quietest region.
        let plan = plan_chunks(&p.energy, p.duration, 2.0, 1.5);
        assert!(plan.len() >= 2);
        let out = dir.path().join("c0.m4a");
        cut_chunk(&m4a, plan[0].0, plan[0].1, &out, ChunkFormat::M4a).await.unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 1000);
        let out2 = dir.path().join("c0.aac");
        cut_chunk(&m4a, plan[0].0, plan[0].1, &out2, ChunkFormat::Adts).await.unwrap();
        assert_eq!(&std::fs::read(&out2).unwrap()[..2], &[0xFF, 0xF1]);
    }

    #[tokio::test]
    async fn rejects_non_audio() {
        let dir = tempfile::tempdir().unwrap();
        let bogus = dir.path().join("notes.mp3");
        std::fs::write(&bogus, b"this is not audio at all").unwrap();
        let e = prepare(&bogus, &dir.path().join("o.m4a"), &AtomicBool::new(false), |_| {}).await.unwrap_err();
        assert!(e.code == "unsupported_audio" || e.code == "no_audio", "{e:?}");
    }
}
