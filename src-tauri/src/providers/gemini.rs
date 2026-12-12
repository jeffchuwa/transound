//! Google Gemini API: audio transcription via structured JSON output, and streaming text.
use super::{check, read_sse, ChatResult, Ctx, SttOptions, SttResult};
use crate::error::{AppError, Result};
use crate::library::Segment;
use base64::Engine;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn model_path(model: &str) -> String {
    let m = model.trim_start_matches("models/");
    format!("models/{m}")
}

fn text_of(v: &Value) -> String {
    let mut out = String::new();
    if let Some(parts) = v.pointer("/candidates/0/content/parts").and_then(Value::as_array) {
        for p in parts {
            if p.get("thought").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            if let Some(t) = p.get("text").and_then(Value::as_str) {
                out.push_str(t);
            }
        }
    }
    out
}

fn usage(v: &Value) -> (u64, u64) {
    (
        v.pointer("/usageMetadata/promptTokenCount").and_then(Value::as_u64).unwrap_or(0),
        v.pointer("/usageMetadata/candidatesTokenCount").and_then(Value::as_u64).unwrap_or(0),
    )
}

fn blocked(v: &Value) -> Option<AppError> {
    if let Some(r) = v.pointer("/promptFeedback/blockReason").and_then(Value::as_str) {
        return Some(AppError::new("blocked", format!("Blocked by Gemini: {r}")));
    }
    match v.pointer("/candidates/0/finishReason").and_then(Value::as_str) {
        Some(r @ ("SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "RECITATION")) => {
            Some(AppError::new("blocked", format!("Blocked by Gemini: {r}")))
        }
        _ => None,
    }
}

pub async fn transcribe(ctx: &Ctx, model: &str, path: &Path, duration: f64, opts: &SttOptions) -> Result<SttResult> {
    let bytes = tokio::fs::read(path).await?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    let mut seg_props = json!({
        "start": {"type": "NUMBER"},
        "end": {"type": "NUMBER"},
        "text": {"type": "STRING"},
    });
    let mut required = vec!["start", "text"];
    if opts.diarize {
        seg_props["speaker"] = json!({"type": "STRING"});
        required.push("speaker");
    }
    let body = json!({
        "contents": [{"role": "user", "parts": [
            {"inline_data": {"mime_type": "audio/aac", "data": b64}},
            {"text": opts.gemini_prompt},
        ]}],
        "generationConfig": {
            "temperature": 0,
            "responseMimeType": "application/json",
            "responseSchema": {
                "type": "OBJECT",
                "properties": {"segments": {"type": "ARRAY", "items": {"type": "OBJECT", "properties": seg_props, "required": required}}},
                "required": ["segments"],
            },
        },
    });
    let resp = check(
        ctx.http
            .post(format!("{}/v1beta/{}:generateContent", ctx.base, model_path(model)))
            .header("x-goog-api-key", &ctx.key)
            .timeout(Duration::from_secs(900))
            .json(&body)
            .send()
            .await?,
    )
    .await?;
    let v: Value = resp.json().await?;
    if let Some(e) = blocked(&v) {
        return Err(e);
    }
    let text = text_of(&v);
    let (i, o) = usage(&v);
    let mut r = parse_segments(&text, duration, opts.diarize)?;
    r.input_tokens = i;
    r.output_tokens = o;
    Ok(r)
}

fn parse_segments(text: &str, duration: f64, diarize: bool) -> Result<SttResult> {
    let cleaned = text.trim().trim_start_matches("```json").trim_start_matches("```").trim_end_matches("```");
    let v: Value = serde_json::from_str(cleaned)
        .map_err(|e| AppError::new("parse", format!("Gemini returned malformed JSON: {e}")))?;
    let arr = v.get("segments").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut segs: Vec<Segment> = arr
        .iter()
        .filter_map(|s| {
            let text = s.get("text").and_then(Value::as_str)?.trim().to_string();
            if text.is_empty() {
                return None;
            }
            let start = s.get("start").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, duration);
            let end = s.get("end").and_then(Value::as_f64).unwrap_or(-1.0);
            let speaker = if diarize { s.get("speaker").and_then(Value::as_str).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()) } else { None };
            Some(Segment { start, end, speaker, text })
        })
        .collect();
    // Repair missing/invalid end times from the next start.
    for i in 0..segs.len() {
        let next = segs.get(i + 1).map(|n| n.start).unwrap_or(duration);
        if segs[i].end <= segs[i].start || segs[i].end > duration {
            segs[i].end = next.max(segs[i].start);
        }
    }
    Ok(SttResult { fine: !segs.is_empty(), speakers: diarize, segments: segs, ..Default::default() })
}

pub async fn chat(
    ctx: &Ctx,
    model: &str,
    system: &str,
    user: &str,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<ChatResult> {
    let body = json!({
        "systemInstruction": {"parts": [{"text": system}]},
        "contents": [{"role": "user", "parts": [{"text": user}]}],
    });
    let resp = check(
        ctx.http
            .post(format!("{}/v1beta/{}:streamGenerateContent?alt=sse", ctx.base, model_path(model)))
            .header("x-goog-api-key", &ctx.key)
            .json(&body)
            .send()
            .await?,
    )
    .await?;
    let mut result = ChatResult::default();
    read_sse(resp, cancel, |_, data| {
        let v: Value = serde_json::from_str(data)?;
        if let Some(e) = blocked(&v) {
            return Err(e);
        }
        let t = text_of(&v);
        if !t.is_empty() {
            result.text.push_str(&t);
            on_delta(&t);
        }
        let (i, o) = usage(&v);
        if i > 0 {
            result.input_tokens = i;
        }
        if o > 0 {
            result.output_tokens = o;
        }
        Ok(())
    })
    .await?;
    if result.text.trim().is_empty() {
        return Err(AppError::new("empty", "The model returned no text."));
    }
    Ok(result)
}

pub async fn list_models(ctx: &Ctx) -> Result<Vec<String>> {
    let resp = check(
        ctx.http
            .get(format!("{}/v1beta/models?pageSize=1000", ctx.base))
            .header("x-goog-api-key", &ctx.key)
            .timeout(Duration::from_secs(30))
            .send()
            .await?,
    )
    .await?;
    let v: Value = resp.json().await?;
    Ok(v.get("models")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter(|m| {
                    m.get("supportedGenerationMethods")
                        .and_then(Value::as_array)
                        .is_some_and(|ms| ms.iter().any(|x| x.as_str() == Some("generateContent")))
                })
                .filter_map(|m| m.get("name").and_then(Value::as_str).map(|n| n.trim_start_matches("models/").to_string()))
                .collect()
        })
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_repairs_segments() {
        let r = parse_segments(
            r#"{"segments":[{"start":0,"end":0,"speaker":"Speaker 1","text":"你好"},{"start":3.5,"text":"world"},{"start":2,"text":"  "}]}"#,
            10.0,
            true,
        )
        .unwrap();
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.segments[0].end, 3.5);
        assert_eq!(r.segments[1].end, 10.0);
        assert_eq!(r.segments[0].speaker.as_deref(), Some("Speaker 1"));
    }

    #[test]
    fn malformed_json_is_an_error() {
        assert_eq!(parse_segments("not json", 5.0, false).unwrap_err().code, "parse");
    }

    #[test]
    fn skips_thought_parts() {
        let v = json!({"candidates":[{"content":{"parts":[{"text":"thinking","thought":true},{"text":"answer"}]}}]});
        assert_eq!(text_of(&v), "answer");
    }
}
