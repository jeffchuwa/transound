// Typed wrappers around the Rust commands and events.
import { invoke } from "@tauri-apps/api/core";

export type ProviderId = "openai" | "anthropic" | "gemini" | "compatible";
export const PROVIDERS: ProviderId[] = ["openai", "anthropic", "gemini", "compatible"];

export interface StepModel { provider: ProviderId; model: string }
export interface ProviderConfig { baseUrl: string; name: string }
export interface CustomTemplate { id: string; name: string; prompt: string }

export interface Settings {
  uiLanguage: "system" | "en" | "zh-Hans";
  theme: "system" | "light" | "dark";
  exportDir: string | null;
  askBeforeRun: boolean;
  autoOptimize: boolean;
  autoSummarize: boolean;
  providers: Record<ProviderId, ProviderConfig>;
  transcribe: StepModel;
  optimize: StepModel;
  summarize: StepModel;
  language: string;
  diarize: boolean;
  optimizeStyle: string;
  summaryTemplate: string;
  summaryLanguages: string[];
  glossary: string;
  customTemplates: CustomTemplate[];
  promptOverrides: Record<string, string>;
  autoCheckUpdates: boolean;
  autoInstallUpdates: boolean;
  notifyOnFinish: boolean;
}

export interface Bootstrap {
  settings: Settings;
  systemLang: "en" | "zh-Hans";
  version: string;
  keys: Record<ProviderId, boolean>;
  ffmpeg: boolean;
  libraryDir: string;
}

export interface ErrorInfo { code: string; message: string }
export interface StepState { status: string; progress: number; error?: ErrorInfo | null; detail?: string | null }
export interface VersionInfo { n: number; provider: string; model: string; variant: string; createdAt: string; edited: boolean }
export interface ArtifactVersions { current: number | null; versions: VersionInfo[] }
export interface TranscriptInfo { provider: string; model: string; language: string; fineTimestamps: boolean; speakers: boolean; createdAt: string; edited: boolean }
export interface Usage { step: string; provider: string; model: string; audioSec: number; inputTokens: number; outputTokens: number; at: string }

export interface ProjectMeta {
  id: string;
  title: string;
  createdAt: string;
  updatedAt: string;
  sourcePath: string;
  sourceName: string;
  sourceBytes: number;
  durationSec: number | null;
  status: "new" | "queued" | "running" | "done" | "error" | "cancelled";
  steps: { prepare: StepState; transcribe: StepState; optimize: StepState; summaries: Record<string, StepState> };
  transcript: TranscriptInfo | null;
  optimized: ArtifactVersions;
  summaries: Record<string, ArtifactVersions>;
  usage: Usage[];
  lastRun: RunRequest | null;
}

export interface ProjectData {
  meta: ProjectMeta;
  transcript: string | null;
  optimized: string | null;
  summaries: Record<string, string>;
  audioPath: string | null;
}

export interface TranscribeReq { provider: ProviderId; model: string; language: string; diarize: boolean }
export interface OptimizeReq { provider: ProviderId; model: string; style: string }
export interface SummaryReq { provider: ProviderId; model: string; template: string; languages: string[] }
export interface RunRequest { transcribe: TranscribeReq | null; optimize: OptimizeReq | null; summaries: SummaryReq | null }

export interface PromptDef { key: string; text: string }
export type ArtifactKind = "transcript" | "optimized" | "summary";

export const api = {
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  setApiKey: (provider: ProviderId, key: string) => invoke<Record<ProviderId, boolean>>("set_api_key", { provider, key }),
  listModels: (provider: ProviderId, kind: "chat" | "stt") => invoke<string[]>("list_models", { provider, kind }),
  listProjects: () => invoke<ProjectMeta[]>("list_projects"),
  getProject: (id: string) => invoke<ProjectData>("get_project", { id }),
  importFiles: (paths: string[]) => invoke<ProjectMeta[]>("import_files", { paths }),
  runProject: (id: string, req: RunRequest) => invoke<void>("run_project", { id, req }),
  cancelProject: (id: string) => invoke<void>("cancel_project", { id }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),
  renameProject: (id: string, title: string) => invoke<ProjectMeta>("rename_project", { id, title }),
  saveText: (id: string, kind: ArtifactKind, lang: string | null, text: string) => invoke<ProjectMeta>("save_text", { id, kind, lang, text }),
  setVersion: (id: string, kind: ArtifactKind, lang: string | null, n: number) => invoke<ProjectMeta>("set_version", { id, kind, lang, n }),
  removeSummary: (id: string, lang: string) => invoke<ProjectMeta>("remove_summary", { id, lang }),
  exportFile: (id: string, kind: ArtifactKind, lang: string | null, format: string, path: string) => invoke<void>("export_file", { id, kind, lang, format, path }),
  exportBundle: (id: string, dir: string) => invoke<string>("export_bundle", { id, dir }),
  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  projectDir: (id: string) => invoke<string>("project_dir", { id }),
  builtinPrompts: () => invoke<PromptDef[]>("builtin_prompts"),
  uiReady: () => invoke<string[]>("ui_ready"),
  printPage: () => invoke<void>("print_page"),
};

/** Normalize anything thrown by invoke into ErrorInfo. */
export function toError(e: unknown): ErrorInfo {
  if (e && typeof e === "object" && "code" in e) return e as ErrorInfo;
  return { code: "internal", message: String(e) };
}
