//! A single error type carried to the UI as `{ code, message }`.
//! The UI translates `code` into a localized explanation and hint.
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, AppError>;

impl AppError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
    pub fn cancelled() -> Self {
        Self::new("cancelled", "Cancelled")
    }
    pub fn info(&self) -> ErrorInfo {
        ErrorInfo { code: self.code.to_string(), message: self.message.clone() }
    }
    /// Errors worth retrying automatically with backoff.
    pub fn retryable(&self) -> bool {
        matches!(self.code, "rate_limit" | "server" | "network" | "timeout")
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        self.info().serialize(s)
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::new("io", e.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::new("parse", e.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            AppError::new("timeout", e.to_string())
        } else if e.is_decode() {
            AppError::new("parse", e.to_string())
        } else {
            AppError::new("network", e.to_string())
        }
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::new("internal", e.to_string())
    }
}
