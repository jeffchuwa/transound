//! Text helpers: timestamps, transcript rendering, token estimates, windowing, subtitles.
use crate::library::Segment;

pub fn fmt_ts(sec: f64) -> String {
    let s = sec.max(0.0) as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

fn fmt_sub_ts(sec: f64, sep: char) -> String {
    let ms = (sec.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02}{}{:03}",
        ms / 3_600_000,
        (ms % 3_600_000) / 60_000,
        (ms % 60_000) / 1000,
        sep,
        ms % 1000
    )
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

/// Rough token estimate that works for both CJK and alphabetic text.
pub fn estimate_tokens(s: &str) -> usize {
    let (mut cjk, mut other) = (0usize, 0usize);
    for c in s.chars() {
        if is_cjk(c) {
            cjk += 1;
        } else {
            other += 1;
        }
    }
    cjk + other / 4 + 1
}

/// Split at sentence ends (., !, ?, 。, ！, ？) keeping the punctuation.
fn split_sentences(p: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in p.chars() {
        cur.push(c);
        if matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '\n') {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Split text into windows of at most ~`max_tokens`, on paragraph boundaries where possible.
pub fn split_windows(text: &str, max_tokens: usize) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        if estimate_tokens(para) <= max_tokens {
            pieces.push(para.to_string());
        } else {
            // An oversized paragraph: break it at sentences.
            let mut cur = String::new();
            for s in split_sentences(para) {
                if !cur.is_empty() && estimate_tokens(&cur) + estimate_tokens(&s) > max_tokens {
                    pieces.push(std::mem::take(&mut cur).trim().to_string());
                }
                cur.push_str(&s);
            }
            if !cur.trim().is_empty() {
                pieces.push(cur.trim().to_string());
            }
        }
    }
    let mut windows: Vec<String> = Vec::new();
    let mut cur = String::new();
    for p in pieces {
        if !cur.is_empty() && estimate_tokens(&cur) + estimate_tokens(&p) > max_tokens {
            windows.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push_str("\n\n");
        }
        cur.push_str(&p);
    }
    if !cur.is_empty() {
        windows.push(cur);
    }
    windows
}

/// The last `n` characters of `s` (character-safe).
pub fn tail_chars(s: &str, n: usize) -> String {
    let count = s.chars().count();
    s.chars().skip(count.saturating_sub(n)).collect()
}

/// Render segments as readable Markdown paragraphs with timestamps and speakers.
pub fn render_transcript(segments: &[Segment]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < segments.len() {
        let first = &segments[i];
        let mut para = first.text.trim().to_string();
        let mut j = i + 1;
        while j < segments.len() {
            let s = &segments[j];
            let same_speaker = s.speaker == first.speaker;
            let long = s.end - first.start > 60.0 || para.chars().count() > 600;
            if !same_speaker || (first.speaker.is_none() && long) || (first.speaker.is_some() && long && para.chars().count() > 1200) {
                break;
            }
            let t = s.text.trim();
            if !t.is_empty() {
                let joiner = match (para.chars().last(), t.chars().next()) {
                    (Some(a), Some(b)) if is_cjk(a) || is_cjk(b) => "",
                    _ => " ",
                };
                para.push_str(joiner);
                para.push_str(t);
            }
            j += 1;
        }
        if !para.is_empty() {
            out.push_str(&format!("[{}] ", fmt_ts(first.start)));
            if let Some(sp) = &first.speaker {
                out.push_str(&format!("**{sp}:** "));
            }
            out.push_str(&para);
            out.push_str("\n\n");
        }
        i = j;
    }
    out.trim_end().to_string() + "\n"
}

/// Split long subtitle cues so each line stays readable.
fn cue_text(seg: &Segment) -> String {
    match &seg.speaker {
        Some(sp) => format!("{sp}: {}", seg.text.trim()),
        None => seg.text.trim().to_string(),
    }
}

pub fn to_srt(segments: &[Segment]) -> String {
    let mut out = String::new();
    for (i, s) in segments.iter().filter(|s| !s.text.trim().is_empty()).enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            fmt_sub_ts(s.start, ','),
            fmt_sub_ts(s.end, ','),
            cue_text(s)
        ));
    }
    out
}

pub fn to_vtt(segments: &[Segment]) -> String {
    let mut out = String::from("WEBVTT\n\n");
    for s in segments.iter().filter(|s| !s.text.trim().is_empty()) {
        out.push_str(&format!("{} --> {}\n{}\n\n", fmt_sub_ts(s.start, '.'), fmt_sub_ts(s.end, '.'), cue_text(s)));
    }
    out
}

/// Strip Markdown markers for a plain-text export.
pub fn markdown_to_plain(md: &str) -> String {
    let mut out = String::new();
    for line in md.lines() {
        let l = line.trim_start_matches('#').trim_start();
        let l = if line.starts_with('#') { l } else { line };
        let l = l.replace("**", "").replace("__", "");
        let l = if let Some(rest) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            format!("• {rest}")
        } else {
            l
        };
        out.push_str(&l);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: f64, end: f64, sp: Option<&str>, t: &str) -> Segment {
        Segment { start, end, speaker: sp.map(String::from), text: t.into() }
    }

    #[test]
    fn timestamps() {
        assert_eq!(fmt_ts(3723.9), "01:02:03");
        assert_eq!(fmt_sub_ts(61.5, ','), "00:01:01,500");
    }

    #[test]
    fn tokens_cjk_vs_latin() {
        assert!(estimate_tokens("你好世界") >= 4);
        assert!(estimate_tokens("hello world") <= 4);
    }

    #[test]
    fn windows_respect_limit_and_keep_all_text() {
        let text = (0..50).map(|i| format!("Paragraph {i} has some words in it.")).collect::<Vec<_>>().join("\n\n");
        let w = split_windows(&text, 60);
        assert!(w.len() > 1);
        assert!(w.iter().all(|x| estimate_tokens(x) <= 70));
        assert_eq!(w.join("\n\n"), text);
    }

    #[test]
    fn oversized_paragraph_is_split_at_sentences() {
        let para = "这是一句话。".repeat(200);
        let w = split_windows(&para, 100);
        assert!(w.len() > 5);
        assert_eq!(w.concat(), para);
    }

    #[test]
    fn renders_speakers_and_merges_cjk_without_spaces() {
        let segs = vec![
            seg(0.0, 2.0, Some("A"), "大家好"),
            seg(2.0, 4.0, Some("A"), "今天开会"),
            seg(4.0, 6.0, Some("B"), "OK"),
        ];
        let md = render_transcript(&segs);
        assert_eq!(md, "[00:00:00] **A:** 大家好今天开会\n\n[00:00:04] **B:** OK\n");
    }

    #[test]
    fn srt_and_vtt() {
        let segs = vec![seg(0.0, 1.5, None, "Hi"), seg(1.5, 3.0, Some("B"), "Yo")];
        assert_eq!(to_srt(&segs), "1\n00:00:00,000 --> 00:00:01,500\nHi\n\n2\n00:00:01,500 --> 00:00:03,000\nB: Yo\n\n");
        assert!(to_vtt(&segs).starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:01.500\nHi"));
    }

    #[test]
    fn tail_is_char_safe() {
        assert_eq!(tail_chars("你好世界", 2), "世界");
    }
}
