<p align="center"><img src="assets/icon.png" width="112" alt="Transound icon"></p>

<h1 align="center">Transound</h1>

<p align="center">Transcribe a recording, clean up the transcript, and summarize it in the languages you choose.<br>
A small Mac app that works with OpenAI, Anthropic, Gemini or any OpenAI-compatible API.</p>

<p align="center"><a href="#中文">中文说明</a></p>

---

## What it does

1. **Transcribe**: speech to text with timestamps, and speaker labels when the model supports them.
2. **Optimize**: the same content, cleaned up and reorganized: filler words removed, punctuation fixed, split into paragraphs (or topic sections). It stays in the spoken language and never invents content.
3. **Summarize**: in one or several languages at once (简体中文 + English, …), with templates for a brief, a detailed summary, meeting minutes, lecture notes or an interview, or your own prompt.

Each step can use a different provider and model. **OpenAI is the default.**

- Common formats: MP3, M4A, AAC, WAV, AIFF, CAF, FLAC, OGG/Opus, WebM, WMA, AMR, 3GP, and the audio track of MP4/MOV/MKV.
- Long recordings are split at quiet moments and processed in parallel.
- Export to Markdown, plain text, Word, PDF, SRT and VTT subtitles.
- English and Chinese interface, following your system language (changeable in Settings).
- Updates itself from GitHub Releases.

## Install

Requires a Mac with **Apple Silicon** (M1 or later) and **macOS 11** or later.

1. Download the latest `Transound_x.y.z_aarch64.dmg` from [Releases](https://github.com/jeffchuwa/transound/releases/latest).
2. Open it and drag **Transound** to Applications.
3. Open Transound, go to **Settings → Providers**, and paste an API key.

### API keys

| Provider | Transcription | Optimize & summarize | Get a key |
|---|---|---|---|
| OpenAI (default) | ✅ `gpt-4o-transcribe`, `gpt-4o-transcribe-diarize`, `whisper-1` | ✅ | [platform.openai.com](https://platform.openai.com/api-keys) |
| Google Gemini | ✅ (audio-capable models) | ✅ | [aistudio.google.com](https://aistudio.google.com/apikey) |
| Anthropic | – (Claude does not accept audio) | ✅ | [console.anthropic.com](https://console.anthropic.com/settings/keys) |
| OpenAI-compatible | ✅ if the server has `/audio/transcriptions` | ✅ | DeepSeek, Groq, OpenRouter, Ollama, LM Studio… |

Keys are stored in the macOS Keychain. You pay the provider directly for what you use; Transound shows the tokens each step used.

## Privacy

Your audio and text go only to the provider you pick for each step. Transound has no server, no account and no analytics. Recordings and results are kept as plain files in `~/Library/Application Support/com.jeffchuwa.transound/library`, one folder per recording.

## Build from source

You need Xcode Command Line Tools, [Rust](https://rustup.rs) and Node.js 20+.

```bash
git clone https://github.com/jeffchuwa/transound.git
cd transound
npm ci
npm run ffmpeg        # builds the audio-only ffmpeg sidecar from source (~3 minutes, once)
npm run tauri dev     # run in development
npm run check         # type-check, translation check, Rust tests
```

`npm run tauri build -- --bundles app` makes an unsigned `.app`. Signed releases: see [docs/RELEASING.md](docs/RELEASING.md).

Design notes: [docs/DESIGN.md](docs/DESIGN.md).

## License

MIT. The bundled `ffmpeg` is LGPL-2.1+; see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

---

<a id="中文"></a>

## 中文

Transound 是一个 Mac 小工具：把录音**转成文字**，把转录稿**整理优化**成通顺的文字，再用你选择的**一种或多种语言写摘要**。支持 OpenAI（默认）、Anthropic、Gemini 以及任何兼容 OpenAI 接口的服务。

### 功能

1. **转录**：带时间戳；模型支持时可标注说话人。
2. **优化**：去掉“嗯、啊、那个”等口头语，修正标点和识别错误，分段（或按主题分节）。保持原语言，不编造内容。
3. **摘要**：可同时生成多种语言（如简体中文 + English），内置简要、详细、会议纪要、课堂笔记、访谈等模板，也可以自定义提示词。

- 每一步都可以单独选择服务商和模型。
- 支持常见格式：MP3、M4A、AAC、WAV、AIFF、FLAC、OGG/Opus、WebM、WMA、AMR，以及 MP4/MOV/MKV 视频里的音轨。
- 长录音会在停顿处自动切分并并行处理。
- 可导出 Markdown、纯文本、Word、PDF、SRT/VTT 字幕。
- 界面支持中文和英文，默认跟随系统语言，可在设置中切换。
- 通过 GitHub Releases 自动更新。

### 安装

需要 **Apple 芯片**（M1 及以后）的 Mac，**macOS 11** 或更新版本。

1. 从 [Releases](https://github.com/jeffchuwa/transound/releases/latest) 下载最新的 `Transound_x.y.z_aarch64.dmg`。
2. 打开后把 **Transound** 拖到“应用程序”。
3. 打开 Transound，进入 **设置 → 服务商**，粘贴 API 密钥。

密钥保存在 macOS 钥匙串中。费用由你直接向服务商支付，Transound 会显示每一步消耗的 token。

### 隐私

音频和文字只会发送给你为每一步选择的服务商。Transound 没有服务器、不需要注册、不收集任何数据。录音和结果以普通文件保存在 `~/Library/Application Support/com.jeffchuwa.transound/library`，每个录音一个文件夹。

### 从源码构建

见上方 [Build from source](#build-from-source)。

### 许可

MIT。内置的 `ffmpeg` 采用 LGPL-2.1+，详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
