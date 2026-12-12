//! AI providers behind one small interface: transcribe audio, stream a chat reply, list models.
pub mod anthropic;
pub mod gemini;
pub mod openai;

use crate::audio::ChunkFormat;
use crate::error::{AppError, Result};
use crate::library::Segment;
use crate::settings::{ProviderId, Settings};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;
use std::time::Duration;

static HTTP: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(300))
        .user_agent(concat!("Transound/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
});

pub struct Ctx {
    pub id: ProviderId,
    pub base: String,
    pub key: String,
    pub http: reqwest::Client,
}

impl Ctx {
    pub fn new(settings: &Settings, id: ProviderId) -> Result<Ctx> {
        let base = settings.base_url(id);
        if base.is_empty() {
            return Err(AppError::new("no_base_url", "Set the server address for the OpenAI-compatible provider in Settings."));
        }
        let key = crate::secrets::get(id).unwrap_or_default();
        // A local OpenAI-compatible server (Ollama, LM Studio…) may need no key.
        if key.is_empty() && id != ProviderId::Compatible {
            return Err(AppError::new("no_key", format!("No API key for {}", id.as_str())));
        }
        Ok(Ctx { id, base, key, http: HTTP.clone() })
    }

    /// For tests: point at a mock server.
    #[cfg(test)]
    pub fn test(id: ProviderId, base: &str) -> Ctx {
        Ctx { id, base: base.to_string(), key: "test-key".into(), http: HTTP.clone() }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SttOptions {
    /// ISO-639-1 code, or None for auto-detect.
    pub language: Option<String>,
    pub diarize: bool,
    /// Glossary / vocabulary hint.
    pub glossary: String,
    /// Full prompt for providers that transcribe through a chat model (Gemini).
    pub gemini_prompt: String,
}

#[derive(Debug, Clone, Default)]
pub struct SttResult {
    /// Times relative to the start of the chunk.
    pub segments: Vec<Segment>,
    pub fine: bool,
    pub speakers: bool,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatResult {
    pub text: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelKind {
    Chat,
    Stt,
}

pub fn chunk_format(id: ProviderId) -> ChunkFormat {
    match id {
        ProviderId::Gemini => ChunkFormat::Adts,
        _ => ChunkFormat::M4a,
    }
}

/// Target chunk length in seconds. Gemini handles longer clips per request.
pub fn chunk_seconds(id: ProviderId) -> f64 {
    match id {
        ProviderId::Gemini => 900.0,
        _ => 600.0,
    }
}

pub async fn transcribe(ctx: &Ctx, model: &str, path: &Path, duration: f64, opts: &SttOptions) -> Result<SttResult> {
    match ctx.id {
        ProviderId::Openai | ProviderId::Compatible => openai::transcribe(ctx, model, path, duration, opts).await,
        ProviderId::Gemini => gemini::transcribe(ctx, model, path, duration, opts).await,
        ProviderId::Anthropic => Err(AppError::new("unsupported", "Claude cannot transcribe audio. Choose another provider for transcription.")),
    }
}

/// Stream a reply. `on_delta` receives text pieces as they arrive.
pub async fn chat(
    ctx: &Ctx,
    model: &str,
    system: &str,
    user: &str,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<ChatResult> {
    let mut attempt = 0;
    loop {
        let mut emitted = false;
        let mut wrapped = |s: &str| {
            emitted = true;
            on_delta(s)
        };
        let r = match ctx.id {
            ProviderId::Openai | ProviderId::Compatible => openai::chat(ctx, model, system, user, cancel, &mut wrapped).await,
            ProviderId::Anthropic => anthropic::chat(ctx, model, system, user, cancel, &mut wrapped).await,
            ProviderId::Gemini => gemini::chat(ctx, model, system, user, cancel, &mut wrapped).await,
        };
        match r {
            Err(e) if e.retryable() && !emitted && attempt < 3 => {
                attempt += 1;
                backoff(attempt, cancel).await?;
            }
            other => return other,
        }
    }
}

pub async fn list_models(ctx: &Ctx, kind: ModelKind) -> Result<Vec<String>> {
    let all = match ctx.id {
        ProviderId::Openai | ProviderId::Compatible => openai::list_models(ctx).await?,
        ProviderId::Anthropic => anthropic::list_models(ctx).await?,
        ProviderId::Gemini => gemini::list_models(ctx).await?,
    };
    let mut out: Vec<String> = all.into_iter().filter(|m| model_matches(ctx.id, kind, m)).collect();
    out.sort();
    out.dedup();
    out.reverse();
    Ok(out)
}

fn model_matches(id: ProviderId, kind: ModelKind, m: &str) -> bool {
    let l = m.to_lowercase();
    match (id, kind) {
        (ProviderId::Openai, ModelKind::Stt) => l.contains("transcribe") || l.contains("whisper"),
        (ProviderId::Openai, ModelKind::Chat) => {
            let chat_family = l.starts_with("gpt-") || l.starts_with("chatgpt") || (l.starts_with('o') && l.chars().nth(1).is_some_and(|c| c.is_ascii_digit()));
            let excluded = ["embedding", "tts", "whisper", "transcribe", "dall-e", "image", "audio", "realtime", "moderation", "search", "computer-use", "instruct"];
            chat_family && !excluded.iter().any(|x| l.contains(x))
        }
        (ProviderId::Gemini, _) => {
            l.contains("gemini") && !["embedding", "tts", "image", "live", "native-audio", "robotics"].iter().any(|x| l.contains(x))
        }
        (ProviderId::Anthropic, ModelKind::Chat) => true,
        (ProviderId::Anthropic, ModelKind::Stt) => false,
        (ProviderId::Compatible, _) => true,
    }
}

pub async fn backoff(attempt: u32, cancel: &AtomicBool) -> Result<()> {
    let ms = 2000u64 * 2u64.pow(attempt.saturating_sub(1)) + (attempt as u64 * 137) % 500;
    let deadline = std::time::Instant::now() + Duration::from_millis(ms);
    while std::time::Instant::now() < deadline {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::cancelled());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(())
}

/// Run `f` with up to 4 attempts on retryable errors.
pub async fn retry<T, F, Fut>(cancel: &AtomicBool, mut f: F) -> Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T>>,
{
    let mut attempt = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::cancelled());
        }
        match f().await {
            Err(e) if e.retryable() && attempt < 3 => {
                attempt += 1;
                backoff(attempt, cancel).await?;
            }
            other => return other,
        }
    }
}

/// Pull a human-readable message out of the common JSON error shapes.
fn error_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        let e = v.get("error").unwrap_or(&v);
        if let Some(m) = e.get("message").and_then(|m| m.as_str()) {
            return m.to_string();
        }
        if let Some(m) = e.as_str() {
            return m.to_string();
        }
        if let Some(m) = v.get("detail").and_then(|m| m.as_str()) {
            return m.to_string();
        }
    }
    body.chars().take(500).collect()
}

pub fn map_http_error(status: u16, body: &str) -> AppError {
    let msg = crate::secrets::redact(&error_message(body));
    let lower = body.to_lowercase();
    let code: &'static str = match status {
        401 | 403 => {
            if lower.contains("region") || lower.contains("country") || lower.contains("location") {
                "region"
            } else {
                "invalid_key"
            }
        }
        402 => "quota",
        429 => {
            if lower.contains("insufficient_quota") || lower.contains("billing") || lower.contains("credit") || lower.contains("exceeded your current quota") {
                "quota"
            } else {
                "rate_limit"
            }
        }
        413 => "too_large",
        404 => {
            if lower.contains("model") { "model_not_found" } else { "http" }
        }
        400 | 422 => {
            if lower.contains("model") && (lower.contains("not found") || lower.contains("does not exist") || lower.contains("invalid model") || lower.contains("not supported")) {
                "model_not_found"
            } else if lower.contains("credit balance") {
                "quota"
            } else if lower.contains("too large") || lower.contains("maximum content size") || lower.contains("too long") || lower.contains("context length") || lower.contains("context_length") {
                "too_large"
            } else {
                "bad_request"
            }
        }
        500..=599 => "server",
        _ => "http",
    };
    AppError::new(code, format!("HTTP {status}: {msg}"))
}

pub async fn check(resp: reqwest::Response) -> Result<reqwest::Response> {
    if resp.status().is_success() {
        return Ok(resp);
    }
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    Err(map_http_error(status, &body))
}

/// Read a server-sent-event stream, calling `on(event, data)` for each event.
pub async fn read_sse(
    resp: reqwest::Response,
    cancel: &AtomicBool,
    mut on: impl FnMut(&str, &str) -> Result<()>,
) -> Result<()> {
    let mut stream = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::new();
    let mut event = String::new();
    let mut data = String::new();
    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::cancelled());
        }
        buf.extend_from_slice(&chunk?);
        while let Some(pos) = buf.iter().position(|b| *b == b'\n') {
            let line_bytes: Vec<u8> = buf.drain(..=pos).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            let line = line.trim_end_matches(['\n', '\r']);
            if line.is_empty() {
                if !data.is_empty() {
                    on(&event, &data)?;
                }
                event.clear();
                data.clear();
            } else if let Some(v) = line.strip_prefix("event:") {
                event = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data.push_str(v.strip_prefix(' ').unwrap_or(v));
            }
        }
    }
    if !data.is_empty() {
        on(&event, &data)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_common_errors() {
        assert_eq!(map_http_error(401, r#"{"error":{"message":"Incorrect API key sk-abcdefghijklmnop"}}"#).code, "invalid_key");
        assert!(!map_http_error(401, r#"{"error":{"message":"Incorrect API key sk-abcdefghijklmnop"}}"#).message.contains("abcdefghijkl"));
        assert_eq!(map_http_error(429, r#"{"error":{"code":"insufficient_quota"}}"#).code, "quota");
        assert_eq!(map_http_error(429, r#"{"error":{"message":"Rate limit reached"}}"#).code, "rate_limit");
        assert_eq!(map_http_error(404, r#"{"error":{"message":"The model `x` does not exist"}}"#).code, "model_not_found");
        assert_eq!(map_http_error(400, r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low"}}"#).code, "quota");
        assert_eq!(map_http_error(503, "overloaded").code, "server");
        assert_eq!(map_http_error(403, r#"{"error":{"message":"User location is not supported"}}"#).code, "region");
    }

    #[test]
    fn filters_models() {
        assert!(model_matches(ProviderId::Openai, ModelKind::Stt, "gpt-4o-transcribe"));
        assert!(!model_matches(ProviderId::Openai, ModelKind::Chat, "gpt-4o-transcribe"));
        assert!(model_matches(ProviderId::Openai, ModelKind::Chat, "gpt-5-mini"));
        assert!(model_matches(ProviderId::Openai, ModelKind::Chat, "o3"));
        assert!(!model_matches(ProviderId::Openai, ModelKind::Chat, "text-embedding-3-small"));
        assert!(!model_matches(ProviderId::Openai, ModelKind::Chat, "omni-moderation-latest"));
        assert!(model_matches(ProviderId::Gemini, ModelKind::Chat, "gemini-2.5-flash"));
        assert!(!model_matches(ProviderId::Gemini, ModelKind::Chat, "gemini-embedding-001"));
    }
}

/// End-to-end tests of each provider's HTTP + streaming handling against a local mock server.
#[cfg(test)]
mod http_tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Serve one canned response; returns the base URL and a handle yielding the raw request.
    async fn mock(status: &str, content_type: &str, body: &str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (status, ct, body) = (status.to_string(), content_type.to_string(), body.to_string());
        let h = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 65536];
            loop {
                let n = sock.read(&mut buf).await.unwrap();
                req.extend_from_slice(&buf[..n]);
                let s = String::from_utf8_lossy(&req).to_string();
                if let Some(idx) = s.find("\r\n\r\n") {
                    let len = s.lines()
                        .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap()))
                        .unwrap_or(0);
                    if req.len() >= idx + 4 + len {
                        break;
                    }
                }
                if n == 0 { break; }
            }
            let resp = format!("HTTP/1.1 {status}\r\ncontent-type: {ct}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            sock.write_all(resp.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&req).to_string()
        });
        (format!("http://{addr}"), h)
    }

    #[tokio::test]
    async fn openai_chat_stream_with_usage() {
        let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n\n\
data: {\"choices\":[{\"delta\":{\"content\":\" world\"},\"finish_reason\":\"stop\"}]}\n\n\
data: {\"choices\":[],\"usage\":{\"prompt_tokens\":11,\"completion_tokens\":3}}\n\ndata: [DONE]\n\n";
        let (base, h) = mock("200 OK", "text/event-stream", sse).await;
        let ctx = Ctx::test(ProviderId::Openai, &base);
        let mut got = String::new();
        let r = chat(&ctx, "gpt-x", "sys", "user", &AtomicBool::new(false), &mut |d| got.push_str(d)).await.unwrap();
        assert_eq!(r.text, "你好 world");
        assert_eq!(got, "你好 world");
        assert_eq!((r.input_tokens, r.output_tokens), (11, 3));
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /chat/completions"));
        assert!(req.to_lowercase().contains("authorization: bearer test-key"));
        assert!(req.contains("\"include_usage\":true"));
    }

    #[tokio::test]
    async fn anthropic_stream() {
        let sse = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":20}}}\n\n\
event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi\"}}\n\n\
event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":5}}\n\n";
        let (base, h) = mock("200 OK", "text/event-stream", sse).await;
        let ctx = Ctx::test(ProviderId::Anthropic, &base);
        let r = chat(&ctx, "claude-x", "sys", "user", &AtomicBool::new(false), &mut |_| {}).await.unwrap();
        assert_eq!((r.text.as_str(), r.input_tokens, r.output_tokens), ("Hi", 20, 5));
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1/messages"));
        assert!(req.contains("x-api-key: test-key"));
        assert!(req.contains("\"system\":\"sys\""));
    }

    #[tokio::test]
    async fn gemini_stream_skips_thoughts() {
        let sse = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hmm\",\"thought\":true}]}}]}\n\n\
data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Answer\"}]}}],\"usageMetadata\":{\"promptTokenCount\":7,\"candidatesTokenCount\":2}}\n\n";
        let (base, h) = mock("200 OK", "text/event-stream", sse).await;
        let ctx = Ctx::test(ProviderId::Gemini, &base);
        let r = chat(&ctx, "gemini-x", "sys", "user", &AtomicBool::new(false), &mut |_| {}).await.unwrap();
        assert_eq!((r.text.as_str(), r.input_tokens, r.output_tokens), ("Answer", 7, 2));
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /v1beta/models/gemini-x:streamGenerateContent?alt=sse"));
    }

    #[tokio::test]
    async fn invalid_key_is_not_retried() {
        let (base, _h) = mock("401 Unauthorized", "application/json", r#"{"error":{"message":"Incorrect API key"}}"#).await;
        let ctx = Ctx::test(ProviderId::Openai, &base);
        let e = chat(&ctx, "m", "s", "u", &AtomicBool::new(false), &mut |_| {}).await.unwrap_err();
        assert_eq!(e.code, "invalid_key");
    }

    #[tokio::test]
    async fn openai_transcription_multipart() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("c.m4a");
        std::fs::write(&f, b"fake").unwrap();
        let (base, h) = mock("200 OK", "application/json", r#"{"text":"hello there"}"#).await;
        let ctx = Ctx::test(ProviderId::Openai, &base);
        let opts = SttOptions { language: Some("en".into()), glossary: "Transound".into(), ..Default::default() };
        let r = transcribe(&ctx, "gpt-4o-transcribe", &f, 9.0, &opts).await.unwrap();
        assert_eq!(r.segments[0].text, "hello there");
        assert_eq!(r.segments[0].end, 9.0);
        let req = h.await.unwrap();
        assert!(req.starts_with("POST /audio/transcriptions"));
        assert!(req.contains("name=\"language\"\r\n\r\nen"));
        assert!(req.contains("Vocabulary: Transound"));
        assert!(req.contains("name=\"response_format\"\r\n\r\njson"));
    }

    #[tokio::test]
    async fn gemini_transcription_structured() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("c.aac");
        std::fs::write(&f, b"fake").unwrap();
        let inner = r#"{\"segments\":[{\"start\":0.5,\"end\":2,\"text\":\"你好\"}]}"#;
        let body = format!(r#"{{"candidates":[{{"content":{{"parts":[{{"text":"{inner}"}}]}}}}]}}"#);
        let (base, h) = mock("200 OK", "application/json", &body).await;
        let ctx = Ctx::test(ProviderId::Gemini, &base);
        let r = transcribe(&ctx, "gemini-x", &f, 5.0, &SttOptions::default()).await.unwrap();
        assert!(r.fine);
        assert_eq!(r.segments[0].text, "你好");
        let req = h.await.unwrap();
        assert!(req.contains("\"responseMimeType\":\"application/json\""));
        assert!(req.contains("\"mime_type\":\"audio/aac\""));
    }
}
