//! Built-in prompt templates. Any of them can be overridden in Settings → Prompts.
//! Placeholders use `{{name}}`.
use crate::settings::Settings;
use serde::Serialize;
use std::collections::BTreeMap;

pub const OPTIMIZE_SYSTEM: &str = r#"You are an expert transcript editor. You receive part {{part}} of {{total}} of an automatic speech-recognition transcript. Rewrite it according to the style below.

Rules:
- Write in the same language(s) as the transcript. Never translate. Keep mixed-language speech (e.g. Chinese with English terms) as spoken.
- Never add facts, opinions or content that is not in the transcript, and do not summarize: keep all substantive content.
- Fix obvious speech-recognition errors using context and the glossary. If a word is unintelligible or you are unsure, write [?] instead of guessing.
- Timestamps such as [00:12:34] mark where a paragraph starts in the audio. Keep them at the start of the paragraphs they belong to; when you merge paragraphs keep the first timestamp.
- Keep speaker labels such as **Speaker A:** when present. Labels may be inconsistent between parts; keep them as given.
- Output Markdown only: no preamble, no closing remarks, no code fences, no document title.

Style: {{style}}

Glossary (correct spellings of names and terms; may be empty):
{{glossary}}"#;

pub const STYLE_CLEAN: &str = "Clean. Stay as close to verbatim as possible. Remove filler words (um, uh, like, you know; 嗯, 啊, 呃, 那个, 就是 when used as filler), false starts, stutters and accidental repetitions. Fix punctuation and capitalization. Break into paragraphs at natural pauses or topic shifts. Do not rephrase.";

pub const STYLE_READABLE: &str = "Readable. Do everything the clean style does, then lightly rephrase awkward spoken sentences into fluent, natural written sentences while keeping the meaning, tone and the speaker's own voice. Merge fragments into complete sentences and group related sentences into well-formed paragraphs. Use the glossary spellings consistently.";

pub const STYLE_STRUCTURED: &str = "Structured. Do everything the readable style does, then organize the text into sections with short, descriptive Markdown headings (## Heading) wherever the topic changes. Use bullet lists only where the speaker is clearly enumerating items. Keep a timestamp at the start of each section when available. Do not number the headings.";

pub const OPTIMIZE_CONTEXT: &str = "For continuity only (do not repeat it), the previous part ended with:\n\"\"\"\n{{previous}}\n\"\"\"\n\nNow rewrite this part:\n\n";

pub const SUMMARY_SYSTEM: &str = r#"You write summaries of transcripts of recordings.

Write the summary in {{language}}, regardless of the language of the transcript.

Rules:
- Use only information from the transcript. Never invent facts, names, numbers or decisions.
- When the summary language differs from the spoken language, give proper nouns (people, companies, products, places) in {{language}}, with the original spelling in parentheses on first mention only if it is written differently. Never repeat a name that is spelled the same, as in "Transound (Transound)".
- Timestamps such as [00:12:34] in the transcript show where something was said; include them where the template asks for them.
- Output Markdown only: no preamble or closing remarks, no code fences.

Template: {{template}}

The template names its sections in English only to describe them. Write every heading in {{language}}: for example "Key points" is "要点" in Simplified Chinese and "Puntos clave" in Spanish. Keep the English headings only when {{language}} is English. The first word of the template is its name: never write it, translated or not, as a title or label.

Glossary (correct spellings of names and terms; may be empty):
{{glossary}}"#;

pub const TEMPLATE_BRIEF: &str = "Brief. Start with a 3–5 sentence overview paragraph. Then a section '## Key points' with 3–8 concise bullet points.";

pub const TEMPLATE_DETAILED: &str = "Detailed. Start with a short overview paragraph. Then one ## section per major topic in the order discussed, each with the main points, important details, numbers and notable quotes (with timestamps). End with '## Takeaways' as bullet points.";

pub const TEMPLATE_MINUTES: &str = "Meeting minutes. Sections: '## Overview' (purpose and context, 2–3 sentences), '## Participants' (only if names or roles can be identified; otherwise omit), '## Discussion' (bullets per topic), '## Decisions' (bullets; write 'None recorded' if none), '## Action items' (a Markdown table with columns Owner | Task | Due — use '—' when unknown), '## Open questions'.";

pub const TEMPLATE_LECTURE: &str = "Lecture / learning notes. Sections: '## Overview', '## Key concepts' (each concept with a one or two sentence explanation), '## Details and examples', '## Definitions' (term: definition, if any), '## Review questions' (3–5 questions that test understanding, without answers).";

pub const TEMPLATE_INTERVIEW: &str = "Interview. Start with a short overview of who is interviewed (if identifiable) and the main themes. Then '## Highlights' as question → answer pairs summarizing the most important exchanges, then '## Notable quotes' (verbatim quotes translated into the summary language when needed, with timestamps).";

pub const SUMMARY_MAP: &str = "You are summarizing a long transcript in parts. This is part {{part}} of {{total}}. Write detailed notes in {{language}} that capture every key point, decision, action item, name, number and notable quote (with timestamps) from this part. These notes will be merged into a final summary later, so do not add an introduction or conclusion. Output Markdown only.";

pub const SUMMARY_REDUCE_INTRO: &str = "The transcript was too long to read at once, so here are detailed notes taken from its consecutive parts. Write the summary from these notes.\n\n";

pub const TRANSCRIBE_GEMINI: &str = r#"Transcribe this audio clip verbatim in the language(s) actually spoken. Do not translate, summarize or clean up the speech; keep every sentence.{{language_hint}}
Return JSON matching the schema: a list of segments in order. Each segment is one sentence or short utterance with:
- "start": seconds from the beginning of THIS clip (a number),
- "end": seconds from the beginning of THIS clip,
{{speaker_rule}}- "text": the exact words.
Glossary (correct spellings of names and terms; may be empty):
{{glossary}}"#;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PromptDef {
    pub key: &'static str,
    pub text: &'static str,
}

pub fn builtins() -> Vec<PromptDef> {
    vec![
        PromptDef { key: "optimize.system", text: OPTIMIZE_SYSTEM },
        PromptDef { key: "optimize.style.clean", text: STYLE_CLEAN },
        PromptDef { key: "optimize.style.readable", text: STYLE_READABLE },
        PromptDef { key: "optimize.style.structured", text: STYLE_STRUCTURED },
        PromptDef { key: "summary.system", text: SUMMARY_SYSTEM },
        PromptDef { key: "summary.template.brief", text: TEMPLATE_BRIEF },
        PromptDef { key: "summary.template.detailed", text: TEMPLATE_DETAILED },
        PromptDef { key: "summary.template.minutes", text: TEMPLATE_MINUTES },
        PromptDef { key: "summary.template.lecture", text: TEMPLATE_LECTURE },
        PromptDef { key: "summary.template.interview", text: TEMPLATE_INTERVIEW },
        PromptDef { key: "summary.map", text: SUMMARY_MAP },
        PromptDef { key: "transcribe.gemini", text: TRANSCRIBE_GEMINI },
    ]
}

/// The prompt for `key`, honouring a non-empty user override.
pub fn get(settings: &Settings, key: &str) -> String {
    if let Some(o) = settings.prompt_overrides.get(key).filter(|o| !o.trim().is_empty()) {
        return o.clone();
    }
    builtins().into_iter().find(|p| p.key == key).map(|p| p.text.to_string()).unwrap_or_default()
}

pub fn render(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), v);
    }
    out
}

pub fn style_instructions(settings: &Settings, style: &str) -> String {
    let key = match style {
        "clean" => "optimize.style.clean",
        "structured" => "optimize.style.structured",
        _ => "optimize.style.readable",
    };
    get(settings, key)
}

pub fn template_instructions(settings: &Settings, template: &str) -> String {
    if let Some(c) = settings.custom_templates.iter().find(|c| c.id == template) {
        return c.prompt.clone();
    }
    let key = match template {
        "detailed" => "summary.template.detailed",
        "minutes" => "summary.template.minutes",
        "lecture" => "summary.template.lecture",
        "interview" => "summary.template.interview",
        _ => "summary.template.brief",
    };
    get(settings, key)
}

/// English name of a summary language code, for prompts. Unknown values are used as typed.
pub fn language_name(code: &str) -> String {
    let names: BTreeMap<&str, &str> = [
        ("zh-Hans", "Simplified Chinese (简体中文)"),
        ("zh-Hant", "Traditional Chinese (繁體中文)"),
        ("en", "English"),
        ("ja", "Japanese (日本語)"),
        ("ko", "Korean (한국어)"),
        ("es", "Spanish (Español)"),
        ("fr", "French (Français)"),
        ("de", "German (Deutsch)"),
        ("pt", "Portuguese (Português)"),
        ("ru", "Russian (Русский)"),
        ("it", "Italian (Italiano)"),
        ("vi", "Vietnamese (Tiếng Việt)"),
    ]
    .into_iter()
    .collect();
    names.get(code).map(|s| s.to_string()).unwrap_or_else(|| code.to_string())
}

pub fn glossary_or_none(settings: &Settings) -> String {
    let g = settings.glossary.trim();
    if g.is_empty() { "(none)".into() } else { g.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_replaces_placeholders() {
        assert_eq!(render("a {{x}} b {{y}} {{x}}", &[("x", "1"), ("y", "2")]), "a 1 b 2 1");
    }

    #[test]
    fn overrides_win_when_non_empty() {
        let mut s = Settings::default();
        assert!(get(&s, "summary.template.brief").starts_with("Brief"));
        s.prompt_overrides.insert("summary.template.brief".into(), "  ".into());
        assert!(get(&s, "summary.template.brief").starts_with("Brief"));
        s.prompt_overrides.insert("summary.template.brief".into(), "Mine".into());
        assert_eq!(get(&s, "summary.template.brief"), "Mine");
    }

    #[test]
    fn custom_template_lookup() {
        let mut s = Settings::default();
        s.custom_templates.push(crate::settings::CustomTemplate { id: "c1".into(), name: "X".into(), prompt: "Do X".into() });
        assert_eq!(template_instructions(&s, "c1"), "Do X");
        assert_eq!(language_name("zh-Hans"), "Simplified Chinese (简体中文)");
        assert_eq!(language_name("Swahili"), "Swahili");
    }
}
