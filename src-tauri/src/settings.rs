//! User settings (non-secret). API keys live in the Keychain, see `secrets.rs`.
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    Openai,
    Anthropic,
    Gemini,
    Compatible,
}

impl ProviderId {
    pub const ALL: [ProviderId; 4] =
        [ProviderId::Openai, ProviderId::Anthropic, ProviderId::Gemini, ProviderId::Compatible];
    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderId::Openai => "openai",
            ProviderId::Anthropic => "anthropic",
            ProviderId::Gemini => "gemini",
            ProviderId::Compatible => "compatible",
        }
    }
    pub fn default_base_url(&self) -> &'static str {
        match self {
            ProviderId::Openai => "https://api.openai.com/v1",
            ProviderId::Anthropic => "https://api.anthropic.com",
            ProviderId::Gemini => "https://generativelanguage.googleapis.com",
            ProviderId::Compatible => "",
        }
    }
    pub fn can_transcribe(&self) -> bool {
        !matches!(self, ProviderId::Anthropic)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderConfig {
    /// Empty = the provider's official endpoint.
    pub base_url: String,
    /// Display name, used for the OpenAI-compatible provider.
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ProvidersConfig {
    pub openai: ProviderConfig,
    pub anthropic: ProviderConfig,
    pub gemini: ProviderConfig,
    pub compatible: ProviderConfig,
}

impl ProvidersConfig {
    pub fn get(&self, id: ProviderId) -> &ProviderConfig {
        match id {
            ProviderId::Openai => &self.openai,
            ProviderId::Anthropic => &self.anthropic,
            ProviderId::Gemini => &self.gemini,
            ProviderId::Compatible => &self.compatible,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StepModel {
    pub provider: ProviderId,
    pub model: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CustomTemplate {
    pub id: String,
    pub name: String,
    pub prompt: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// "system" | "en" | "zh-Hans"
    pub ui_language: String,
    /// "system" | "light" | "dark"
    pub theme: String,
    pub export_dir: Option<String>,
    pub ask_before_run: bool,
    pub auto_optimize: bool,
    pub auto_summarize: bool,
    pub providers: ProvidersConfig,
    pub transcribe: StepModel,
    pub optimize: StepModel,
    pub summarize: StepModel,
    /// "auto" or an ISO-639-1 code such as "zh" / "en".
    pub language: String,
    pub diarize: bool,
    /// "clean" | "readable" | "structured"
    pub optimize_style: String,
    /// "brief" | "detailed" | "minutes" | "lecture" | "interview" | custom template id
    pub summary_template: String,
    /// Empty = follow the interface language.
    pub summary_languages: Vec<String>,
    pub glossary: String,
    pub custom_templates: Vec<CustomTemplate>,
    pub prompt_overrides: BTreeMap<String, String>,
    pub auto_check_updates: bool,
    pub notify_on_finish: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ui_language: "system".into(),
            theme: "system".into(),
            export_dir: None,
            ask_before_run: true,
            auto_optimize: true,
            auto_summarize: true,
            providers: ProvidersConfig::default(),
            transcribe: StepModel { provider: ProviderId::Openai, model: "gpt-4o-transcribe".into() },
            optimize: StepModel { provider: ProviderId::Openai, model: "gpt-5-mini".into() },
            summarize: StepModel { provider: ProviderId::Openai, model: "gpt-5-mini".into() },
            language: "auto".into(),
            diarize: false,
            optimize_style: "readable".into(),
            summary_template: "brief".into(),
            summary_languages: vec![],
            glossary: String::new(),
            custom_templates: vec![],
            prompt_overrides: BTreeMap::new(),
            auto_check_updates: true,
            notify_on_finish: true,
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        crate::library::write_atomic(path, serde_json::to_string_pretty(self)?.as_bytes())
    }

    pub fn base_url(&self, id: ProviderId) -> String {
        let configured = self.providers.get(id).base_url.trim().trim_end_matches('/');
        if configured.is_empty() {
            id.default_base_url().to_string()
        } else {
            configured.to_string()
        }
    }
}
