import type { ProviderId } from "./api";

export const DEFAULT_CHAT_MODEL: Record<ProviderId, string> = {
  openai: "gpt-5.4-mini",
  anthropic: "claude-sonnet-5-5",
  gemini: "gemini-2.5-flash",
  compatible: "",
};

export const DEFAULT_STT_MODEL: Record<ProviderId, string> = {
  openai: "gpt-4o-transcribe",
  anthropic: "",
  gemini: "gemini-2.5-flash",
  compatible: "whisper-1",
};

/** Suggestions shown before the live model list loads. */
export const SUGGESTED_STT: Record<ProviderId, string[]> = {
  openai: ["gpt-4o-transcribe", "gpt-4o-mini-transcribe", "gpt-4o-transcribe-diarize", "whisper-1"],
  anthropic: [],
  gemini: ["gemini-2.5-flash", "gemini-2.5-pro"],
  compatible: ["whisper-1"],
};

export const PROVIDER_NAMES: Record<ProviderId, string> = {
  openai: "OpenAI",
  anthropic: "Anthropic (Claude)",
  gemini: "Google Gemini",
  compatible: "OpenAI-compatible",
};

export const SPOKEN_LANGUAGES = ["auto", "zh", "en", "ja", "ko", "es", "fr", "de", "pt", "ru", "it", "vi"];

/** Summary languages, shown by their own names. */
export const SUMMARY_LANGUAGES: { code: string; name: string }[] = [
  { code: "zh-Hans", name: "简体中文" },
  { code: "zh-Hant", name: "繁體中文" },
  { code: "en", name: "English" },
  { code: "ja", name: "日本語" },
  { code: "ko", name: "한국어" },
  { code: "es", name: "Español" },
  { code: "fr", name: "Français" },
  { code: "de", name: "Deutsch" },
  { code: "pt", name: "Português" },
  { code: "ru", name: "Русский" },
  { code: "it", name: "Italiano" },
  { code: "vi", name: "Tiếng Việt" },
];

export function languageName(code: string): string {
  return SUMMARY_LANGUAGES.find((l) => l.code === code)?.name ?? code;
}

export const OPTIMIZE_STYLES = ["clean", "readable", "structured"] as const;
export const BUILTIN_TEMPLATES = ["brief", "detailed", "minutes", "lecture", "interview"] as const;

export const AUDIO_EXTENSIONS = ["mp3", "m4a", "aac", "wav", "aiff", "aif", "caf", "flac", "ogg", "oga", "opus", "webm", "wma", "amr", "3gp", "mp4", "mov", "m4v", "mkv"];
