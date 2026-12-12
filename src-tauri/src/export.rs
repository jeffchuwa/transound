//! Export to Markdown, plain text, Word, and subtitles.
use crate::error::{AppError, Result};
use crate::library::{optimized_file, summary_file, Library, ProjectMeta};
use crate::text;
use docx_rs::{Docx, Paragraph, Run, RunFonts};
use std::path::{Path, PathBuf};

/// The current text of an artifact: "transcript", "optimized" or "summary" (+ language).
pub fn artifact_text(lib: &Library, meta: &ProjectMeta, kind: &str, lang: Option<&str>) -> Option<String> {
    match kind {
        "transcript" => lib.read_text(&meta.id, "transcript.md"),
        "optimized" => meta.optimized.current.and_then(|n| lib.read_text(&meta.id, &optimized_file(n))),
        "summary" => {
            let lang = lang?;
            let n = meta.summaries.get(lang)?.current?;
            lib.read_text(&meta.id, &summary_file(lang, n))
        }
        _ => None,
    }
}

pub fn export_file(lib: &Library, meta: &ProjectMeta, kind: &str, lang: Option<&str>, format: &str, path: &Path) -> Result<()> {
    match format {
        "srt" | "vtt" => {
            let data = lib
                .read_transcript(&meta.id)
                .filter(|_| meta.transcript.as_ref().is_some_and(|t| t.fine_timestamps))
                .ok_or_else(|| AppError::new("no_timestamps", "Subtitles need a transcript with detailed timestamps."))?;
            let out = if format == "srt" { text::to_srt(&data.segments) } else { text::to_vtt(&data.segments) };
            std::fs::write(path, out)?;
        }
        _ => {
            let md = artifact_text(lib, meta, kind, lang).ok_or_else(|| AppError::new("not_found", "Nothing to export yet."))?;
            match format {
                "md" => std::fs::write(path, md)?,
                "txt" => std::fs::write(path, text::markdown_to_plain(&md))?,
                "docx" => write_docx(&md, path)?,
                _ => return Err(AppError::new("bad_request", format!("Unknown format: {format}"))),
            }
        }
    }
    Ok(())
}

fn safe_name(s: &str) -> String {
    let cleaned: String = s.chars().map(|c| if matches!(c, '/' | ':' | '\\' | '\0') { '-' } else { c }).collect();
    cleaned.trim().chars().take(80).collect()
}

/// Write every available artifact into a new folder inside `dir`. Returns the folder.
pub fn export_bundle(lib: &Library, meta: &ProjectMeta, dir: &Path) -> Result<PathBuf> {
    let base = safe_name(&meta.title);
    let mut folder = dir.join(&base);
    let mut i = 2;
    while folder.exists() {
        folder = dir.join(format!("{base} ({i})"));
        i += 1;
    }
    std::fs::create_dir_all(&folder)?;
    if let Some(t) = artifact_text(lib, meta, "transcript", None) {
        std::fs::write(folder.join("transcript.md"), t)?;
    }
    if let Some(t) = artifact_text(lib, meta, "optimized", None) {
        std::fs::write(folder.join("optimized.md"), t)?;
    }
    for lang in meta.summaries.keys() {
        if let Some(t) = artifact_text(lib, meta, "summary", Some(lang)) {
            std::fs::write(folder.join(format!("summary.{}.md", safe_name(lang))), t)?;
        }
    }
    if meta.transcript.as_ref().is_some_and(|t| t.fine_timestamps) {
        if let Some(d) = lib.read_transcript(&meta.id) {
            std::fs::write(folder.join("transcript.srt"), text::to_srt(&d.segments))?;
        }
    }
    Ok(folder)
}

/// Split `**bold**` spans into runs.
fn runs(line: &str, size: usize, all_bold: bool) -> Vec<Run> {
    line.split("**")
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(i, s)| {
            let mut r = Run::new().add_text(s).size(size);
            if all_bold || i % 2 == 1 {
                r = r.bold();
            }
            r
        })
        .collect()
}

fn write_docx(md: &str, path: &Path) -> Result<()> {
    let mut doc = Docx::new().default_fonts(RunFonts::new().ascii("Helvetica Neue").hi_ansi("Helvetica Neue").east_asia("PingFang SC"));
    for raw in md.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() || line.trim_start().starts_with("|-") || line.trim_start().starts_with("| -") || line.trim() == "---" {
            continue;
        }
        let (text, size, bold) = if let Some(h) = line.strip_prefix("### ") {
            (h.to_string(), 26, true)
        } else if let Some(h) = line.strip_prefix("## ") {
            (h.to_string(), 30, true)
        } else if let Some(h) = line.strip_prefix("# ") {
            (h.to_string(), 36, true)
        } else if let Some(b) = line.trim_start().strip_prefix("- ").or_else(|| line.trim_start().strip_prefix("* ")) {
            (format!("• {b}"), 22, false)
        } else if line.trim_start().starts_with('|') {
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
            (cells.join("    "), 22, false)
        } else {
            (line.to_string(), 22, false)
        };
        let mut p = Paragraph::new();
        for r in runs(&text, size, bold) {
            p = p.add_run(r);
        }
        doc = doc.add_paragraph(p);
    }
    let file = std::fs::File::create(path)?;
    doc.build().pack(file).map_err(|e| AppError::new("io", e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn docx_is_a_zip() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.docx");
        super::write_docx("# Title\n\nSome **bold** text 中文\n\n- item\n\n| A | B |\n|---|---|\n| 1 | 2 |", &p).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        assert_eq!(&bytes[..2], b"PK");
    }
}
