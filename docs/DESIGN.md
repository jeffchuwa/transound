# Transound: Design Document (v0.1)

> Status: **approved and implemented** (Tauri 2, Apple Silicon only, public repo `jeffchuwa/transound`).
> This document was written before development and has been updated to match what was built; §12 records the decisions.

---

## 1. What it does

A Mac app that turns an audio recording into three outputs:

1. **Transcript**: speech to text, with timestamps and speaker labels when the model supports them.
2. **Optimized transcript**: the same content, cleaned up and reorganized: filler words removed, punctuation and recognition errors fixed, split into paragraphs and topic sections. It stays in the original spoken language.
3. **Summaries**: in one or more languages you pick (e.g. 简体中文 + English at once), using a template such as brief, detailed, meeting minutes or lecture notes.

Each step can use a different AI provider. **OpenAI is the default for everything.**

### Goals

| # | Requirement | How it's met |
|---|---|---|
| G1 | Transcribe common audio formats | Bundled ffmpeg decodes everything (§5.1) |
| G2 | Reorganize/optimize the transcript | LLM "optimize" step with 3 styles (§5.3) |
| G3 | Summaries in languages you choose | Multi-language summary step (§5.4) |
| G4 | OpenAI, Anthropic and Gemini; OpenAI by default | Provider abstraction, chosen per step (§6) |
| G5 | English/Chinese UI that follows the system, with a manual override | i18n with system detection plus a setting (§8) |
| G6 | Installs on different Macs | Apple Silicon (arm64) build, macOS 11+, signed and notarized (§9) |
| G7 | On GitHub | Repo under `jeffchuwa`, CI builds the releases (§9) |
| G8 | Auto-update | Signed updater fed by GitHub Releases (§9) |

### Out of scope for v1 (possible later)
- Recording inside the app (v1 imports files; Voice Memos, Zoom, phone recordings and so on all work)
- Real-time/live transcription
- Windows/Linux builds (the chosen stack allows them later at little cost)
- A CLI (could share the same Rust core later)

---

## 2. Tech stack decision

### What this Mac has today (checked)
- **Command Line Tools only, no full Xcode.** Per our earlier podx experience, SwiftUI apps **don't compile on macOS 27 with CLT alone** (`@State` became a macro, and macro plugins ship only with Xcode).
- **A Developer ID certificate exists**: `Developer ID Application: JUNFENG CHU`, so the app can be signed and notarized and other Macs will open it without Gatekeeper warnings.
- Node 25 is installed; Rust is not (one-line `rustup` install, no sudo).
- `gh` is logged in as `jeffchuwa`.

### Options

| | **A. Tauri 2 (Rust + web UI)** ✅ recommended | B. SwiftUI native | C. Electron |
|---|---|---|---|
| Builds on this Mac now | ✅ needs only Rust (CLT is enough) | ❌ requires installing Xcode (~15 GB) | ✅ |
| App size | ~15 MB + ffmpeg ≈ 25 MB | ~5 MB + ffmpeg | ~150 MB+ |
| Auto-update | Built-in updater plugin, reads GitHub Releases | Sparkle (mature) | electron-updater |
| UI iteration | Fast; I can test the UI in a browser while developing | Slower without previews | Fast |
| Native feel | Good (native window, menus, WebKit renderer) | Best | OK |
| Later Windows/Linux | Nearly free | No | Yes |

**Recommendation: A (Tauri 2).** It builds with what's installed, stays small, has a first-class GitHub-based updater, and keeps API keys in the Rust side (never exposed to the web UI). B is the right pick only if a 100%-native look matters more to you than installing Xcode.

### Stack details (Option A)
- **Shell:** Tauri 2, Rust stable
- **UI:** React + TypeScript + Vite, i18next for strings, CSS variables for light/dark mode (follows the system)
- **Audio:** bundled **ffmpeg** as a Tauri "sidecar": an arm64 LGPL static build cut down to audio demuxers/decoders (~4 MB), built from source by `scripts/build-ffmpeg.sh`
- **HTTP/streaming:** `reqwest` + SSE parsing in Rust
- **Secrets:** macOS Keychain via the `keyring` crate
- **Storage:** plain files (JSON + Markdown) in the app's data folder, so they're readable without the app

---

## 3. User experience

### 3.1 Main window

```
┌───────────────────────────────────────────────────────────────────────────┐
│ ● ● ●   Transound                                       [⚙︎ Settings]       │
├──────────────────┬────────────────────────────────────────────────────────┤
│ 🔍 Search         │  Team sync 2026-12-10.m4a     48:12 · 18.4 MB           │
│                  │  ┌──────────────────────────────────────────────────┐  │
│ Today            │  │ ✅ Prepare  ✅ Transcribe  ⏳ Optimize 62%  ○ Summary │  │
│ ▸ Team sync  ⏳   │  └──────────────────────────────────────────────────┘  │
│ ▸ Lecture 7  ✅   │  ▶︎ ━━━━━━━●──────────────── 12:04 / 48:12   1.0×       │
│ Yesterday        │  ┌─────────┬───────────┬────────────────────────────┐  │
│ ▸ Interview  ✅   │  │Original │ Optimized │ Summary  [中文][English][+]│  │
│                  │  ├─────────┴───────────┴────────────────────────────┤  │
│                  │  │ ## 1. Q4 roadmap                                  │  │
│                  │  │ [00:01:12] **Speaker A:** We agreed to ship ...   │  │
│                  │  │ [00:02:40] **Speaker B:** The blocker is ...      │  │
│                  │  │  (click a timestamp to jump the player)           │  │
│ ┌──────────────┐ │  └──────────────────────────────────────────────────┘  │
│ │  Drop audio  │ │  [Re-run ▾]  [Copy]  [Export ▾]   Usage: 48 min · 31k tok│
│ │  files here  │ │                                                        │
│ └──────────────┘ │                                                        │
└──────────────────┴────────────────────────────────────────────────────────┘
```

- **Import:** drag & drop onto the window or Dock icon, ⌘O, or Finder → "Open With → Transound". Several files at once join a queue.
- **Run sheet** (appears on import; "Don't ask again" uses the defaults): recording language (auto/specified), speaker labels on/off, optimize style, summary template, summary languages, and which provider/model handles each step.
- **Pipeline bar:** live status per step, cancel, and retry of a failed step without redoing the earlier ones.
- **Tabs:** Original · Optimized · Summary (one sub-tab per language; "+" adds a language later without re-transcribing).
- **Editing:** every tab is editable. Your edits are saved, and re-running a later step uses the edited text.
- **Re-run ▾:** redo any step with a different provider, model, style or template. Earlier versions are kept, so you can switch back.
- **Player:** plays the original audio; timestamps in the text are clickable. The text follows playback when timestamps exist.
- **Export:** Markdown, plain text, Word (.docx), PDF (via the print dialog), SRT/VTT subtitles (when timestamps exist), copy to clipboard. A "bundle" export writes all of them to one folder.
- **Notifications:** a macOS notification when a long job finishes. Jobs keep running while the window is closed, with a Dock badge.

### 3.2 Settings (tabs)
1. **General:** interface language (System / English / 简体中文), theme (System/Light/Dark), default export folder, keep a copy of the audio in the library (on/off), what to run automatically after import.
2. **Providers:** one card per provider (OpenAI, Anthropic, Gemini, OpenAI-compatible) with an API key field (stored in Keychain), optional custom base URL, **Test connection**, and a model list fetched live from the provider.
3. **Defaults:** default provider and model for each step; summary languages and template; optimize style.
4. **Prompts & glossary:** view and edit prompt templates, reset to built-in; a **glossary** of names and terms (e.g. "PUAAWA", people's names) passed to both transcription and the LLM steps to fix spellings.
5. **Updates:** check automatically (default on), "Check now", current version, release notes.

---

## 4. Data model & storage

```
~/Library/Application Support/com.jeffchuwa.transound/
  settings.json                 # non-secret settings incl. prompt overrides (keys live in Keychain)
  library/
    20261210-153000-a1b2c3d4/
      meta.json                 # source path, duration, language, status, usage, versions
      audio.m4a                 # compact mono 16 kHz copy for playback and re-runs (~22 MB/h)
      energy.bin                # loudness envelope (10 frames/s) used to cut chunks at quiet points
      transcript.json           # segments: [{start, end, speaker?, text}]
      transcript.md             # human-readable original
      optimized.v1.md           # one file per version; meta.json records the current one
      summary.zh-Hans.v1.md
      summary.en.v1.md
      chunks/                   # temporary audio chunks, deleted after transcription
```

- A project is a folder, so it can be backed up, synced or opened in any editor.
- `meta.json` records which provider and model produced each artifact and the token/minute usage.

---

## 5. Processing pipeline

```
 Import ─▶ Prepare ─▶ Transcribe ─▶ Optimize ─▶ Summarize (× N languages, in parallel)
            ffmpeg     STT model     LLM           LLM
```

### 5.1 Prepare (local, free)
- **Accepted inputs:** mp3, m4a, aac, wav, aiff, caf, flac, ogg, opus, webm, wma, amr, 3gp, mp4, mov, mkv (audio track); anything else ffmpeg can decode works too.
- One ffmpeg pass reads the duration, writes `audio.m4a` and streams 16-bit PCM over a pipe to compute the loudness envelope. Unreadable, silent-stream or zero-length files fail early with a clear message.
- Convert to **mono 16 kHz, AAC ~48 kbps** (speech-optimized and small: about 22 MB per hour).
- **Chunking:** providers cap upload size (OpenAI: 25 MB per request) and duration. Chunks target 10 minutes (OpenAI/compatible) or 15 minutes (Gemini) and are **cut at the quietest point within ±60 s** of the target, so no word is split and no overlap or seam de-duplication is needed. Chunks are stream-copied from `audio.m4a` (m4a for OpenAI, ADTS AAC for Gemini), so cutting is instant.
- Chunks are transcribed **in parallel (3 at a time)** with retry and exponential backoff, and a failed chunk retries alone.

### 5.2 Transcribe
- Each provider returns segments, which are shifted by the chunk's offset and stitched into `transcript.json`.
- **Language:** auto-detect by default. Specifying it (e.g. Mandarin) improves accuracy, and mixed Chinese/English speech is handled.
- **Glossary** terms are passed as the transcription prompt/hint.
- What each engine supports (shown in the UI as small badges next to the model):

| Engine | Timestamps | Speakers | Notes |
|---|---|---|---|
| OpenAI `gpt-4o-transcribe` (**default**) | per chunk | – | best accuracy/price balance |
| OpenAI `gpt-4o-transcribe-diarize` | per segment | ✅ | chosen when "speaker labels" is on |
| OpenAI `whisper-1` | per segment | – | cheapest; good for subtitles |
| Gemini (audio-capable models) | per segment (prompted) | ✅ (prompted) | accepts long audio in one request |
| Anthropic | – | – | **Claude can't take audio input**, so it's offered for Optimize/Summary only |
| OpenAI-compatible endpoint | depends | depends | e.g. Groq Whisper, a local whisper server |

> Model names change often. The app reads the live model list from each provider, and the table above only seeds defaults and capability badges. That table ships in the app and can be updated with each release.

### 5.3 Optimize (reorganize)
Three styles:

| Style | What it does |
|---|---|
| **Clean** | Near-verbatim: remove fillers (嗯/啊/那个/um/uh), false starts and repetitions; fix punctuation and obvious recognition errors. Nothing is rephrased. |
| **Readable** (default) | Clean, plus light rephrasing into fluent sentences and paragraphs, merged speaker turns, consistent terms from the glossary. |
| **Structured** | Readable, plus topic sections with headings, so it reads like an article or notes. Timestamps stay at section starts. |

- Always **keeps the original language** and never invents content. The prompt requires anything inaudible or unclear to be marked `[?]` rather than guessed.
- **Long recordings:** the transcript is split into ~6k-token windows on paragraph boundaries. Each window gets the glossary plus the tail of the previous window for continuity. Windows run in parallel, then are joined in order.
- The output streams into the tab as it's generated.

### 5.4 Summarize
- **Languages:** pick any number. Presets: 简体中文, 繁體中文, English, 日本語, 한국어, Español, Français, Deutsch, Português, Русский, plus "Other…" (free text). Each language is generated **directly** (not translated from another summary) for natural phrasing, in parallel.
- **Templates** (editable, and you can add your own):
  - **Brief:** 3–5 sentence overview + key points
  - **Detailed:** sectioned summary with key quotes and timestamps
  - **Meeting minutes:** attendees (if identifiable), decisions, action items (owner · task · due), open questions
  - **Lecture/learning notes:** concepts, definitions, examples, review questions
  - **Interview:** Q&A highlights, notable quotes
  - **Custom:** your own prompt
- **Long input:** if the transcript fits the model's context window (most current models hold several hours of speech), it's one call. Otherwise it's map-reduce: summarize the chunks, then merge.
- Proper nouns keep the original spelling in parentheses when the summary language differs from the speech language (a rule carried over from podx).

---

## 6. Provider abstraction

All network calls happen in Rust. The web UI never sees API keys.

```rust
trait Transcriber {
    fn capabilities(&self, model: &str) -> SttCaps;        // timestamps, diarization, max size/duration
    async fn transcribe(&self, chunk: &AudioChunk, opts: &SttOptions) -> Result<Vec<Segment>>;
}

trait ChatModel {
    async fn list_models(&self) -> Result<Vec<ModelInfo>>;
    async fn stream(&self, req: ChatRequest) -> Result<impl Stream<Item = Delta>>; // text deltas + usage
}
```

| Provider | Transcriber | ChatModel | API used |
|---|---|---|---|
| **OpenAI** (default) | ✅ | ✅ | `/v1/audio/transcriptions`, Chat Completions (streaming) |
| **Anthropic** | – | ✅ | Messages API (streaming) |
| **Google Gemini** | ✅ | ✅ | Files API + `generateContent` (streaming) |
| **OpenAI-compatible** | ✅ (if offered) | ✅ | custom base URL: DeepSeek, Qwen/DashScope, OpenRouter, Groq, Ollama, LM Studio… |

- **Per-step choice:** e.g. transcribe with OpenAI, optimize with Claude, summarize with Gemini.
- **Fallback:** if a step's provider has no key, the run sheet says so before starting, instead of failing midway.
- **Errors** are translated into plain language in both UI languages (invalid key, quota exceeded, file too large, network down), each with a "what to do" hint.
- **Usage:** each run records audio minutes and input/output tokens per step. Cost is shown as an estimate from a price table you can edit, since prices change.

---

## 7. Privacy & security
- Audio and text go **only** to the provider you selected for that step. No telemetry, no analytics, no server of our own.
- The only other network traffic is the update check (a GitHub request).
- API keys live in the **macOS Keychain**, never in files, logs or exports. Logs redact anything that looks like a key.
- The repo gets the same guardrails as MirrorMark: a pre-commit hook that blocks secrets, and CI secret scanning.

---

## 8. Internationalization (UI)
- Languages: **English** and **简体中文** (繁體中文 can be added later by dropping in a file).
- **Default:** follows the macOS preferred language order. Any `zh-*` → 简体中文, otherwise English.
- **Override:** Settings → General → Interface language. It switches **instantly** (web UI), and the native menu bar is rebuilt in the new language.
- All strings live in `locales/en.json` and `locales/zh-Hans.json`. CI fails if a key is missing from either file.
- The **interface language is independent of the summary languages**: a Chinese UI can produce English summaries and vice versa. The default summary language follows the UI language.

---

## 9. Packaging, GitHub & auto-update

### 9.1 Build targets
- **Apple Silicon only** (`aarch64-apple-darwin`) `.dmg`, **macOS 11 Big Sur or later** (every M-series Mac). Intel isn't supported, per your decision.
- Signed with the **Developer ID** certificate, **notarized** and stapled, so it opens with a normal double-click on any Mac.

### 9.2 Repository
```
transound/
  src/                 # React UI
  src-tauri/           # Rust core: audio/, providers/, pipeline/, storage/, updater
  src-tauri/binaries/  # ffmpeg sidecar (built by scripts/build-ffmpeg.sh, not committed)
  src/locales/         # en.json, zh-Hans.json
  src-tauri/src/prompts.rs  # built-in prompt templates (overridable in Settings)
  docs/DESIGN.md
  .github/workflows/   # ci.yml, release.yml
```

### 9.3 CI/CD (GitHub Actions)
- **ci.yml** (every push/PR): lint, type-check, Rust unit tests (provider calls mocked with recorded fixtures), UI tests, i18n completeness, secret scan. Tests run with a **clean environment**, so a local `OPENAI_API_KEY` can't make them pass by accident (the lesson from podx).
- **release.yml** (on tag `v*`): build ffmpeg + app for aarch64 → sign → notarize → staple → create the `.dmg` → sign the update package with the updater key → publish a **GitHub Release** with the `.dmg`, the update archive and `latest.json`.
- Secrets stored in GitHub: Developer ID cert (.p12) + password, App Store Connect API key for notarization, updater private key.

### 9.4 Auto-update
- Tauri updater plugin checks `https://github.com/jeffchuwa/transound/releases/latest/download/latest.json` at launch and every 24 h.
- Updates are verified with the updater's public key embedded in the app, in addition to Apple's code signature.
- UX: a non-blocking banner "Version 1.3.0 available, see what's new · Update & Relaunch · Later". It never interrupts a running job, and installs on next quit if you pick "Later".
- **Important:** auto-update needs the release files to be **publicly downloadable**, so the repo should be public (see question 2).
- Optional later: a Homebrew cask (`brew install --cask jeffchuwa/tap/transound`).

---

## 10. Testing plan
- **Unit:** chunk boundaries and seam de-duplication, timestamp offsets, each provider's request/response parsing (fixtures), prompt assembly, i18n.
- **Integration (local only, opt-in):** a smoke test with short Chinese and English sample clips against real APIs, run only when you explicitly pass keys.
- **Format matrix:** a tiny sample of every supported format decodes and chunks correctly (CI).
- **Manual release checklist:** install the `.dmg` on a second Apple Silicon Mac, Gatekeeper opens it cleanly, updating from the previous version works.

---

## 11. Milestones

| # | Milestone | Done when |
|---|---|---|
| M1 | **Skeleton & release pipeline** | Empty bilingual app builds, is signed and notarized, and v0.0.2 auto-updates v0.0.1 from GitHub. (Done first so every later build can update itself.) |
| M2 | **Transcription (OpenAI)** | Drop any supported file → transcript with timestamps; chunking, retry, library, player |
| M3 | **Optimize + Summarize (OpenAI)** | 3 optimize styles, multi-language summaries, templates, editing, versions, export (MD/TXT/DOCX/PDF/SRT) |
| M4 | **More providers** | Anthropic, Gemini, OpenAI-compatible; per-step selection; live model lists |
| M5 | **Polish** | Glossary, usage/cost display, notifications, Finder "Open With", README in EN/中文, v1.0 release |

---

## 12. Decisions (confirmed)

1. **Stack:** Tauri 2.
2. **CPU:** Apple Silicon only, no Intel build.
3. **Repo visibility:** public, `github.com/jeffchuwa/transound`.
4. **Name:** Transound.
5. **Defaults** (kept as proposed):
   - Default transcription `gpt-4o-transcribe`, switching to the diarize model when speaker labels are on
   - Optimize style "Readable"; summary template "Brief"; summary language follows the UI language
   - Library keeps a reference to the original file plus a compact playback copy (`audio.m4a`), not a full copy
   - Minimum macOS 11
