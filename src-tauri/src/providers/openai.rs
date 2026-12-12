//! OpenAI, and any server that speaks the OpenAI API (DeepSeek, Groq, Ollama, LM Studio, OpenRouter…).
use super::{check, read_sse, ChatResult, Ctx, SttOptions, SttResult};
use crate::error::{AppError, Result};
use crate::library::Segment;
use crate::settings::ProviderId;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

fn auth(req: reqwest::RequestBuilder, ctx: &Ctx) -> reqwest::RequestBuilder {
    if ctx.key.is_empty() { req } else { req.bearer_auth(&ctx.key) }
}

/// How a transcription model reports its result.
#[derive(Debug, PartialEq)]
enum SttFormat {
    Plain,
    Verbose,
    Diarized,
}

fn stt_format(model: &str) -> SttFormat {
    let m = model.to_lowercase();
    if m.contains("diarize") {
        SttFormat::Diarized
    } else if m.contains("whisper") {
        SttFormat::Verbose
    } else {
        SttFormat::Plain
    }
}

pub async fn transcribe(ctx: &Ctx, model: &str, path: &Path, duration: f64, opts: &SttOptions) -> Result<SttResult> {
    let bytes = tokio::fs::read(path).await?;
    let fmt = stt_format(model);
    let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("audio.m4a").to_string();
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name(file_name)
        .mime_str("audio/mp4")
        .map_err(|e| AppError::new("internal", e.to_string()))?;
    let mut form = reqwest::multipart::Form::new().part("file", part).text("model", model.to_string());
    form = match fmt {
        SttFormat::Plain => form.text("response_format", "json"),
        SttFormat::Verbose => form.text("response_format", "verbose_json").text("timestamp_granularities[]", "segment"),
        SttFormat::Diarized => form.text("response_format", "diarized_json").text("chunking_strategy", "auto"),
    };
    if let Some(lang) = &opts.language {
        form = form.text("language", lang.clone());
    }
    if fmt != SttFormat::Diarized && !opts.glossary.trim().is_empty() {
        form = form.text("prompt", format!("Vocabulary: {}", opts.glossary.trim()));
    }
    let req = ctx
        .http
        .post(format!("{}/audio/transcriptions", ctx.base))
        .timeout(Duration::from_secs(900))
        .multipart(form);
    let resp = check(auth(req, ctx).send().await?).await?;
    let v: Value = resp.json().await?;
    Ok(parse_transcription(&v, fmt == SttFormat::Diarized, duration))
}

fn parse_transcription(v: &Value, diarized: bool, duration: f64) -> SttResult {
    let mut out = SttResult::default();
    if let Some(u) = v.get("usage") {
        out.input_tokens = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
        out.output_tokens = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
    }
    if let Some(segs) = v.get("segments").and_then(Value::as_array).filter(|s| !s.is_empty()) {
        out.fine = true;
        out.speakers = diarized;
        for s in segs {
            let text = s.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string();
            if text.is_empty() {
                continue;
            }
            let speaker = if diarized {
                s.get("speaker").and_then(Value::as_str).map(|sp| {
                    if sp.len() <= 3 { format!("Speaker {sp}") } else { sp.to_string() }
                })
            } else {
                None
            };
            out.segments.push(Segment {
                start: s.get("start").and_then(Value::as_f64).unwrap_or(0.0),
                end: s.get("end").and_then(Value::as_f64).unwrap_or(0.0),
                speaker,
                text,
            });
        }
    } else {
        let text = v.get("text").and_then(Value::as_str).unwrap_or("").trim().to_string();
        if !text.is_empty() {
            out.segments.push(Segment { start: 0.0, end: duration, speaker: None, text });
        }
    }
    out
}

pub async fn chat(
    ctx: &Ctx,
    model: &str,
    system: &str,
    user: &str,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<ChatResult> {
    let mut body = json!({
        "model": model,
        "stream": true,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
    });
    if ctx.id == ProviderId::Openai {
        body["stream_options"] = json!({"include_usage": true});
    }
    let req = ctx.http.post(format!("{}/chat/completions", ctx.base)).json(&body);
    let resp = check(auth(req, ctx).send().await?).await?;
    let mut result = ChatResult::default();
    let mut finish: Option<String> = None;
    read_sse(resp, cancel, |_, data| {
        if data.trim() == "[DONE]" {
            return Ok(());
        }
        let v: Value = serde_json::from_str(data)?;
        if let Some(err) = v.get("error") {
            let msg = err.get("message").and_then(Value::as_str).unwrap_or("stream error");
            return Err(AppError::new("server", msg.to_string()));
        }
        if let Some(choice) = v.get("choices").and_then(|c| c.get(0)) {
            if let Some(t) = choice.pointer("/delta/content").and_then(Value::as_str) {
                if !t.is_empty() {
                    result.text.push_str(t);
                    on_delta(t);
                }
            }
            if let Some(f) = choice.get("finish_reason").and_then(Value::as_str) {
                finish = Some(f.to_string());
            }
        }
        if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
            result.input_tokens = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
            result.output_tokens = u.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0);
        }
        Ok(())
    })
    .await?;
    if finish.as_deref() == Some("content_filter") {
        return Err(AppError::new("blocked", "The provider's content filter stopped the response."));
    }
    if result.text.trim().is_empty() {
        return Err(AppError::new("empty", "The model returned no text."));
    }
    Ok(result)
}

pub async fn list_models(ctx: &Ctx) -> Result<Vec<String>> {
    let req = ctx.http.get(format!("{}/models", ctx.base)).timeout(Duration::from_secs(30));
    let resp = check(auth(req, ctx).send().await?).await?;
    let v: Value = resp.json().await?;
    Ok(v.get("data")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|m| m.get("id").and_then(Value::as_str).map(String::from)).collect())
        .unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_by_model() {
        assert_eq!(stt_format("gpt-4o-transcribe"), SttFormat::Plain);
        assert_eq!(stt_format("gpt-4o-transcribe-diarize"), SttFormat::Diarized);
        assert_eq!(stt_format("whisper-1"), SttFormat::Verbose);
    }

    #[test]
    fn parses_plain_text() {
        let r = parse_transcription(&json!({"text": " hello ", "usage": {"input_tokens": 5, "output_tokens": 2}}), false, 12.0);
        assert_eq!(r.segments, vec![Segment { start: 0.0, end: 12.0, speaker: None, text: "hello".into() }]);
        assert!(!r.fine);
        assert_eq!((r.input_tokens, r.output_tokens), (5, 2));
    }

    #[test]
    fn parses_diarized_segments() {
        let v = json!({"segments": [
            {"speaker": "A", "start": 0.0, "end": 1.0, "text": "Hi"},
            {"speaker": "B", "start": 1.0, "end": 2.0, "text": " "},
            {"speaker": "B", "start": 2.0, "end": 3.0, "text": "Hello"}
        ]});
        let r = parse_transcription(&v, true, 3.0);
        assert!(r.fine && r.speakers);
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.segments[1].speaker.as_deref(), Some("Speaker B"));
    }
}
