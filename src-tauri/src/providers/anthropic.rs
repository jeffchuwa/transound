//! Anthropic Messages API (text only: Claude does not accept audio input).
use super::{check, read_sse, ChatResult, Ctx};
use crate::error::{AppError, Result};
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

const VERSION: &str = "2023-06-01";

fn headers(req: reqwest::RequestBuilder, ctx: &Ctx) -> reqwest::RequestBuilder {
    req.header("x-api-key", &ctx.key).header("anthropic-version", VERSION)
}

pub async fn chat(
    ctx: &Ctx,
    model: &str,
    system: &str,
    user: &str,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<ChatResult> {
    // Ask for a generous output budget; fall back if the model has a lower ceiling.
    let mut max_tokens = 32000;
    loop {
        let body = json!({
            "model": model,
            "max_tokens": max_tokens,
            "stream": true,
            "system": system,
            "messages": [{"role": "user", "content": user}],
        });
        let req = headers(ctx.http.post(format!("{}/v1/messages", ctx.base)), ctx).json(&body);
        let resp = match check(req.send().await?).await {
            Err(e) if e.code == "bad_request" && e.message.contains("max_tokens") && max_tokens > 8192 => {
                max_tokens = 8192;
                continue;
            }
            other => other?,
        };
        let mut result = ChatResult::default();
        let mut stop_reason = None::<String>;
        read_sse(resp, cancel, |event, data| {
            let v: Value = serde_json::from_str(data)?;
            match event {
                "message_start" => {
                    result.input_tokens = v.pointer("/message/usage/input_tokens").and_then(Value::as_u64).unwrap_or(0);
                }
                "content_block_delta" => {
                    if v.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") {
                        if let Some(t) = v.pointer("/delta/text").and_then(Value::as_str) {
                            result.text.push_str(t);
                            on_delta(t);
                        }
                    }
                }
                "message_delta" => {
                    if let Some(n) = v.pointer("/usage/output_tokens").and_then(Value::as_u64) {
                        result.output_tokens = n;
                    }
                    if let Some(s) = v.pointer("/delta/stop_reason").and_then(Value::as_str) {
                        stop_reason = Some(s.to_string());
                    }
                }
                "error" => {
                    let kind = v.pointer("/error/type").and_then(Value::as_str).unwrap_or("");
                    let msg = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("stream error").to_string();
                    let code = if kind == "overloaded_error" || kind == "api_error" { "server" } else { "bad_request" };
                    return Err(AppError::new(code, msg));
                }
                _ => {}
            }
            Ok(())
        })
        .await?;
        if stop_reason.as_deref() == Some("refusal") {
            return Err(AppError::new("blocked", "The model declined to process this content."));
        }
        if result.text.trim().is_empty() {
            return Err(AppError::new("empty", "The model returned no text."));
        }
        return Ok(result);
    }
}

pub async fn list_models(ctx: &Ctx) -> Result<Vec<String>> {
    let req = headers(ctx.http.get(format!("{}/v1/models?limit=1000", ctx.base)), ctx).timeout(Duration::from_secs(30));
    let resp = check(req.send().await?).await?;
    let v: Value = resp.json().await?;
    Ok(v.get("data")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|m| m.get("id").and_then(Value::as_str).map(String::from)).collect())
        .unwrap_or_default())
}
