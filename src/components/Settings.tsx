import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, toError, type ErrorInfo, type PromptDef, type ProviderId, type Settings, PROVIDERS } from "../api";
import { useApp, type SettingsTab } from "../context";
import { BUILTIN_TEMPLATES, DEFAULT_CHAT_MODEL, DEFAULT_STT_MODEL, OPTIMIZE_STYLES, PROVIDER_NAMES, SPOKEN_LANGUAGES } from "../constants";
import type { UpdateState } from "../updater";
import ModelPicker, { clearModelCache } from "./ModelPicker";
import LanguageChips from "./LanguageChips";
import ErrorBox from "./ErrorBox";

const KEY_URLS: Partial<Record<ProviderId, string>> = {
  openai: "https://platform.openai.com/api-keys",
  anthropic: "https://console.anthropic.com/settings/keys",
  gemini: "https://aistudio.google.com/apikey",
};
const REPO = "https://github.com/jeffchuwa/transound";

function useDraft() {
  const { settings, saveSettings } = useApp();
  return {
    s: settings,
    set: (patch: Partial<Settings>) => saveSettings({ ...settings, ...patch }),
  };
}

function General() {
  const { t } = useTranslation();
  const { boot } = useApp();
  const { s, set } = useDraft();
  return (
    <div className="form">
      <label>{t("settings.uiLanguage")}</label>
      <select value={s.uiLanguage} onChange={(e) => set({ uiLanguage: e.target.value as Settings["uiLanguage"] })}>
        <option value="system">{t("common.system")}</option>
        <option value="en">English</option>
        <option value="zh-Hans">简体中文</option>
      </select>
      <label>{t("settings.theme")}</label>
      <select value={s.theme} onChange={(e) => set({ theme: e.target.value as Settings["theme"] })}>
        <option value="system">{t("common.system")}</option>
        <option value="light">{t("settings.light")}</option>
        <option value="dark">{t("settings.dark")}</option>
      </select>
      <label />
      <div className="col">
        <label className="check"><input type="checkbox" checked={s.askBeforeRun} onChange={(e) => set({ askBeforeRun: e.target.checked })} />{t("settings.askBeforeRun")}</label>
        <label className="check"><input type="checkbox" checked={s.autoOptimize} onChange={(e) => set({ autoOptimize: e.target.checked })} />{t("settings.autoOptimize")}</label>
        <label className="check"><input type="checkbox" checked={s.autoSummarize} onChange={(e) => set({ autoSummarize: e.target.checked })} />{t("settings.autoSummarize")}</label>
        <label className="check"><input type="checkbox" checked={s.notifyOnFinish} onChange={(e) => set({ notifyOnFinish: e.target.checked })} />{t("settings.notify")}</label>
      </div>
      <label>{t("settings.exportDir")}</label>
      <div className="row gap">
        <input readOnly value={s.exportDir ?? ""} placeholder="—" />
        <button onClick={async () => {
          const d = await open({ directory: true });
          if (d && !Array.isArray(d)) set({ exportDir: d });
        }}>{t("settings.chooseFolder")}</button>
        {s.exportDir && <button onClick={() => set({ exportDir: null })}>{t("common.reset")}</button>}
      </div>
      <label>{t("settings.libraryDir")}</label>
      <div className="row gap">
        <code className="small path">{boot.libraryDir}</code>
        <button onClick={() => api.revealPath(boot.libraryDir)}>↗</button>
      </div>
      <label />
      <p className="muted small">{t("settings.privacy")}</p>
    </div>
  );
}

function ProviderCard({ p }: { p: ProviderId }) {
  const { t } = useTranslation();
  const { keys, setKeys } = useApp();
  const { s, set } = useDraft();
  const [key, setKey] = useState("");
  const [testing, setTesting] = useState(false);
  const [result, setResult] = useState<{ ok: true; n: number } | { ok: false; e: ErrorInfo } | null>(null);
  const cfg = s.providers[p];
  const setCfg = (patch: Partial<typeof cfg>) => {
    clearModelCache();
    set({ providers: { ...s.providers, [p]: { ...cfg, ...patch } } });
  };
  const saveKey = async () => {
    setKeys(await api.setApiKey(p, key));
    setKey("");
    clearModelCache();
    setResult(null);
  };
  const test = async () => {
    setTesting(true);
    setResult(null);
    try {
      const models = await api.listModels(p, "chat");
      setResult({ ok: true, n: models.length });
    } catch (e) {
      setResult({ ok: false, e: toError(e) });
    } finally {
      setTesting(false);
    }
  };
  return (
    <div className="card">
      <div className="card-head">
        <strong>{p === "compatible" && cfg.name ? cfg.name : PROVIDER_NAMES[p]}</strong>
        {p === "openai" && <span className="badge">{t("common.default")}</span>}
        <span className="spacer" />
        <span className={`small ${keys[p] ? "ok-text" : "muted"}`}>{keys[p] ? `✓ ${t("settings.keySaved")}` : p === "compatible" ? t("settings.keyOptional") : t("settings.keyMissing")}</span>
      </div>
      {p === "anthropic" && <p className="muted small">{t("settings.anthropicNote")}</p>}
      {p === "compatible" && <p className="muted small">{t("settings.compatHint")}</p>}
      <div className="form">
        {p === "compatible" && (
          <>
            <label>{t("settings.compatName")}</label>
            <input value={cfg.name} placeholder="DeepSeek" onChange={(e) => setCfg({ name: e.target.value })} />
          </>
        )}
        <label>{t("settings.apiKey")}</label>
        <div className="row gap">
          <input type="password" value={key} autoComplete="off" spellCheck={false} placeholder={t("settings.keyPlaceholder")} onChange={(e) => setKey(e.target.value)} onKeyDown={(e) => e.key === "Enter" && key && saveKey()} />
          <button className="primary" disabled={!key.trim()} onClick={saveKey}>{t("common.save")}</button>
          {keys[p] && <button onClick={async () => setKeys(await api.setApiKey(p, ""))}>{t("common.remove")}</button>}
        </div>
        <label>{t("settings.baseUrl")}</label>
        <div className="col">
          <input value={cfg.baseUrl} spellCheck={false} placeholder={p === "compatible" ? "https://api.deepseek.com/v1" : ({ openai: "https://api.openai.com/v1", anthropic: "https://api.anthropic.com", gemini: "https://generativelanguage.googleapis.com" } as Record<string, string>)[p]} onChange={(e) => setCfg({ baseUrl: e.target.value })} />
          {p !== "compatible" && <span className="muted small">{t("settings.baseUrlHint")}</span>}
        </div>
        <label />
        <div className="row gap">
          <button disabled={testing || (!keys[p] && p !== "compatible")} onClick={test}>{testing ? t("common.loading") : t("common.test")}</button>
          {KEY_URLS[p] && <button className="link" onClick={() => openUrl(KEY_URLS[p]!)}>{t("settings.getKey")} ↗</button>}
          {result?.ok && <span className="ok-text small">{t("settings.connected", { n: result.n })}</span>}
        </div>
      </div>
      {result && !result.ok && <ErrorBox error={result.e} />}
    </div>
  );
}

function Providers() {
  return <div className="cards">{PROVIDERS.map((p) => <ProviderCard key={p} p={p} />)}</div>;
}

function StepDefaults(props: { label: string; step: "transcribe" | "optimize" | "summarize" }) {
  const { t } = useTranslation();
  const { s, set } = useDraft();
  const v = s[props.step];
  const kind = props.step === "transcribe" ? "stt" : "chat";
  const options = props.step === "transcribe" ? PROVIDERS.filter((p) => p !== "anthropic") : PROVIDERS;
  return (
    <>
      <label>{props.label}</label>
      <div className="row gap">
        <select value={v.provider} onChange={(e) => {
          const p = e.target.value as ProviderId;
          set({ [props.step]: { provider: p, model: kind === "stt" ? DEFAULT_STT_MODEL[p] : DEFAULT_CHAT_MODEL[p] } });
        }}>
          {options.map((p) => <option key={p} value={p}>{PROVIDER_NAMES[p]}</option>)}
        </select>
        <ModelPicker provider={v.provider} kind={kind} value={v.model} onChange={(m) => set({ [props.step]: { ...v, model: m } })} />
        <span className="muted small">{t("common.model")}</span>
      </div>
    </>
  );
}

function Defaults() {
  const { t } = useTranslation();
  const { s, set } = useDraft();
  return (
    <div className="form">
      <StepDefaults label={t("settings.stepTranscribe")} step="transcribe" />
      <StepDefaults label={t("settings.stepOptimize")} step="optimize" />
      <StepDefaults label={t("settings.stepSummarize")} step="summarize" />
      <label>{t("run.spokenLanguage")}</label>
      <select value={s.language} onChange={(e) => set({ language: e.target.value })}>
        {SPOKEN_LANGUAGES.map((l) => <option key={l} value={l}>{t(`spoken.${l}`)}</option>)}
      </select>
      <label>{t("run.speakers")}</label>
      <label className="check"><input type="checkbox" checked={s.diarize} onChange={(e) => set({ diarize: e.target.checked })} /><span className="muted small">{t("run.speakersHint")}</span></label>
      <label>{t("run.style")}</label>
      <div className="segmented">
        {OPTIMIZE_STYLES.map((st) => <button key={st} className={s.optimizeStyle === st ? "on" : ""} onClick={() => set({ optimizeStyle: st })}>{t(`styles.${st}`)}</button>)}
      </div>
      <label>{t("run.template")}</label>
      <select value={s.summaryTemplate} onChange={(e) => set({ summaryTemplate: e.target.value })}>
        {BUILTIN_TEMPLATES.map((tp) => <option key={tp} value={tp}>{t(`templates.${tp}`)}</option>)}
        {s.customTemplates.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
      </select>
      <label>{t("run.languages")}</label>
      <div className="col">
        <LanguageChips value={s.summaryLanguages} onChange={(v) => set({ summaryLanguages: v })} />
        <span className="muted small">{t("settings.summaryLanguagesHint")}</span>
      </div>
    </div>
  );
}

function Prompts() {
  const { t } = useTranslation();
  const { s, set } = useDraft();
  const [builtins, setBuiltins] = useState<PromptDef[]>([]);
  const [glossary, setGlossary] = useState(s.glossary);
  useEffect(() => {
    api.builtinPrompts().then(setBuiltins);
  }, []);
  const updateTemplate = (i: number, patch: Partial<Settings["customTemplates"][number]>) =>
    set({ customTemplates: s.customTemplates.map((c, j) => (j === i ? { ...c, ...patch } : c)) });
  return (
    <div className="stack">
      <section>
        <h4>{t("settings.glossary")}</h4>
        <p className="muted small">{t("settings.glossaryHint")}</p>
        <textarea rows={4} value={glossary} onChange={(e) => setGlossary(e.target.value)} onBlur={() => glossary !== s.glossary && set({ glossary })} placeholder="Transound, PUAAWA, …" />
      </section>
      <section>
        <h4>{t("settings.customTemplates")}</h4>
        {s.customTemplates.map((c, i) => (
          <div key={c.id} className="card">
            <div className="row gap">
              <input value={c.name} placeholder={t("settings.templateName")} onChange={(e) => updateTemplate(i, { name: e.target.value })} />
              <button onClick={() => set({ customTemplates: s.customTemplates.filter((_, j) => j !== i), summaryTemplate: s.summaryTemplate === c.id ? "brief" : s.summaryTemplate })}>{t("common.remove")}</button>
            </div>
            <textarea rows={4} value={c.prompt} placeholder={t("settings.templatePrompt")} onChange={(e) => updateTemplate(i, { prompt: e.target.value })} />
          </div>
        ))}
        <button onClick={() => set({ customTemplates: [...s.customTemplates, { id: `custom-${Date.now()}`, name: "", prompt: "" }] })}>＋ {t("common.add")}</button>
      </section>
      <section>
        <h4>{t("settings.builtinPrompts")}</h4>
        <p className="muted small">{t("settings.builtinHint")}</p>
        {builtins.map((b) => {
          const ov = s.promptOverrides[b.key] ?? "";
          return (
            <details key={b.key} className="prompt-item">
              <summary>
                <code>{b.key}</code> {ov.trim() && <span className="badge">{t("settings.overridden")}</span>}
              </summary>
              <textarea
                rows={8}
                defaultValue={ov || b.text}
                onBlur={(e) => {
                  const v = e.target.value;
                  const next = { ...s.promptOverrides };
                  if (!v.trim() || v === b.text) delete next[b.key];
                  else next[b.key] = v;
                  set({ promptOverrides: next });
                }}
              />
              {ov.trim() && (
                <button onClick={() => {
                  const next = { ...s.promptOverrides };
                  delete next[b.key];
                  set({ promptOverrides: next });
                }}>{t("common.reset")}</button>
              )}
            </details>
          );
        })}
      </section>
    </div>
  );
}

function Updates(props: { update: UpdateState; onCheck: () => void; onInstall: () => void; busy: boolean }) {
  const { t } = useTranslation();
  const { boot } = useApp();
  const { s, set } = useDraft();
  const u = props.update;
  return (
    <div className="stack about">
      <div className="about-head">
        <div className="app-mark">T</div>
        <div>
          <h3>Transound</h3>
          <div className="muted">{t("settings.version", { v: boot.version })}</div>
          <div className="muted small">{t("app.tagline")}</div>
        </div>
      </div>
      <label className="check"><input type="checkbox" checked={s.autoCheckUpdates} onChange={(e) => set({ autoCheckUpdates: e.target.checked })} />{t("settings.autoUpdate")}</label>
      <label className="check sub"><input type="checkbox" checked={s.autoCheckUpdates && s.autoInstallUpdates} disabled={!s.autoCheckUpdates} onChange={(e) => set({ autoInstallUpdates: e.target.checked })} />{t("settings.autoInstall")}</label>
      <div className="row gap">
        <button onClick={props.onCheck} disabled={u.kind === "checking" || u.kind === "downloading"}>{t("settings.checkNow")}</button>
        {u.kind === "checking" && <span className="muted small">{t("settings.checking")}</span>}
        {u.kind === "none" && <span className="ok-text small">{t("settings.upToDate")}</span>}
        {u.kind === "available" && (
          <>
            <span className="small">{t("update.available", { v: u.update.version })}</span>
            <button className="primary" disabled={props.busy} onClick={props.onInstall}>{t("update.install")}</button>
          </>
        )}
        {u.kind === "downloading" && <span className="muted small">{t("update.downloading", { p: u.percent })}</span>}
        {u.kind === "installed" && <span className="ok-text small">{t("update.installed", { v: u.version })}</span>}
        {u.kind === "error" && <span className="warn-text small">{t("update.failed", { msg: u.message })}</span>}
      </div>
      <button className="link" onClick={() => openUrl(REPO)}>{t("settings.website")} ↗</button>
      <p className="muted small">{t("settings.privacy")}</p>
    </div>
  );
}

export default function SettingsDialog(props: {
  tab: SettingsTab;
  onTab: (t: SettingsTab) => void;
  onClose: () => void;
  update: UpdateState;
  onCheckUpdate: () => void;
  onInstall: () => void;
  busy: boolean;
}) {
  const { t } = useTranslation();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && props.onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props]);
  const tabs: SettingsTab[] = ["general", "providers", "defaults", "prompts", "updates"];
  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && props.onClose()}>
      <div className="modal settings" role="dialog">
        <div className="settings-head">
          <h3>{t("settings.title")}</h3>
          <button className="icon" onClick={props.onClose} aria-label={t("common.close")}>✕</button>
        </div>
        <nav className="settings-tabs">
          {tabs.map((tb) => (
            <button key={tb} className={tb === props.tab ? "active" : ""} onClick={() => props.onTab(tb)}>{t(`settings.tabs.${tb}`)}</button>
          ))}
        </nav>
        <div className="settings-body">
          {props.tab === "general" && <General />}
          {props.tab === "providers" && <Providers />}
          {props.tab === "defaults" && <Defaults />}
          {props.tab === "prompts" && <Prompts />}
          {props.tab === "updates" && <Updates update={props.update} onCheck={props.onCheckUpdate} onInstall={props.onInstall} busy={props.busy} />}
        </div>
      </div>
    </div>
  );
}
