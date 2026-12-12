//! API keys in the macOS Keychain. Keys never reach the web UI or any file.
use crate::error::{AppError, Result};
use crate::settings::ProviderId;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const SERVICE: &str = "com.jeffchuwa.transound";

/// Avoids repeated Keychain reads (and prompts) within one app session.
static CACHE: LazyLock<Mutex<HashMap<ProviderId, Option<String>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn entry(p: ProviderId) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, p.as_str()).map_err(|e| AppError::new("keychain", e.to_string()))
}

pub fn get(p: ProviderId) -> Option<String> {
    if let Some(v) = CACHE.lock().unwrap().get(&p) {
        return v.clone();
    }
    let value = entry(p).ok().and_then(|e| e.get_password().ok()).filter(|k| !k.trim().is_empty());
    CACHE.lock().unwrap().insert(p, value.clone());
    value
}

pub fn has(p: ProviderId) -> bool {
    get(p).is_some()
}

pub fn set(p: ProviderId, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() {
        return delete(p);
    }
    entry(p)?.set_password(key).map_err(|e| AppError::new("keychain", e.to_string()))?;
    CACHE.lock().unwrap().insert(p, Some(key.to_string()));
    Ok(())
}

pub fn delete(p: ProviderId) -> Result<()> {
    match entry(p)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => return Err(AppError::new("keychain", e.to_string())),
    }
    CACHE.lock().unwrap().insert(p, None);
    Ok(())
}

/// Replace anything that looks like an API key, for logs and error messages.
pub fn redact(text: &str) -> String {
    static RE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(sk-[A-Za-z0-9_\-]{8,}|AIza[0-9A-Za-z_\-]{20,}|sk-ant-[A-Za-z0-9_\-]{8,})").unwrap()
    });
    RE.replace_all(text, "[redacted]").into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn redacts_keys() {
        // Built at runtime so the fake keys don't trip secret scanners.
        let input = format!("bad key {}-proj-abcdefghijklmnop and {}SyA1234567890abcdefghijk", "sk", "AIza");
        let s = super::redact(&input);
        assert!(!s.contains("abcdefghijkl"));
        assert_eq!(s.matches("[redacted]").count(), 2);
    }
}
