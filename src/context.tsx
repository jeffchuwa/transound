import { createContext, useContext } from "react";
import type { Bootstrap, ProjectMeta, ProviderId, RunRequest, Settings } from "./api";

/** "full": first processing of new recordings. "again": re-process one recording, every step optional. */
export type RunMode = "full" | "again" | "transcribe" | "optimize" | "summary" | "addLanguage";
export type SettingsTab = "general" | "providers" | "defaults" | "prompts" | "updates";

export interface AppContextValue {
  boot: Bootstrap;
  settings: Settings;
  uiLang: "en" | "zh-Hans";
  keys: Record<ProviderId, boolean>;
  saveSettings: (s: Settings) => Promise<void>;
  setKeys: (k: Record<ProviderId, boolean>) => void;
  openSettings: (tab?: SettingsTab) => void;
  openRunSheet: (ids: string[], mode: RunMode) => void;
  /** Asks for confirmation; true when the recording was deleted. */
  deleteProject: (meta: ProjectMeta) => Promise<boolean>;
  toast: (msg: string, action?: { label: string; run: () => void }) => void;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function useApp(): AppContextValue {
  const v = useContext(AppContext);
  if (!v) throw new Error("AppContext missing");
  return v;
}

/** Summary languages to use by default: the configured ones, else the interface language. */
export function defaultSummaryLanguages(settings: Settings, uiLang: string): string[] {
  return settings.summaryLanguages.length ? settings.summaryLanguages : [uiLang];
}

export function defaultRequest(settings: Settings, uiLang: string): RunRequest {
  return {
    transcribe: { provider: settings.transcribe.provider, model: settings.transcribe.model, language: settings.language, diarize: settings.diarize },
    optimize: settings.autoOptimize ? { provider: settings.optimize.provider, model: settings.optimize.model, style: settings.optimizeStyle } : null,
    summaries: settings.autoSummarize
      ? { provider: settings.summarize.provider, model: settings.summarize.model, template: settings.summaryTemplate, languages: defaultSummaryLanguages(settings, uiLang) }
      : null,
  };
}

/** True when a step in the defaults uses a provider that needs a key and has none. */
export function missingKey(settings: Settings, keys: Record<ProviderId, boolean>): boolean {
  return [settings.transcribe.provider, settings.optimize.provider, settings.summarize.provider].some(
    (p) => p !== "compatible" && !keys[p],
  );
}
