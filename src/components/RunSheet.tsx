import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { api, toError, type ErrorInfo, type ProjectMeta, type ProviderId, type RunRequest } from "../api";
import { defaultSummaryLanguages, useApp, type RunMode } from "../context";
import { BUILTIN_TEMPLATES, DEFAULT_CHAT_MODEL, DEFAULT_STT_MODEL, OPTIMIZE_STYLES, PROVIDER_NAMES, SPOKEN_LANGUAGES } from "../constants";
import ModelPicker from "./ModelPicker";
import LanguageChips from "./LanguageChips";
import ErrorBox from "./ErrorBox";

const STT_PROVIDERS: ProviderId[] = ["openai", "gemini", "compatible"];
const CHAT_PROVIDERS: ProviderId[] = ["openai", "anthropic", "gemini", "compatible"];

function ProviderSelect(props: { value: ProviderId; options: ProviderId[]; onChange: (p: ProviderId) => void }) {
  const { settings } = useApp();
  return (
    <select value={props.value} onChange={(e) => props.onChange(e.target.value as ProviderId)}>
      {props.options.map((p) => (
        <option key={p} value={p}>
          {p === "compatible" && settings.providers.compatible.name ? settings.providers.compatible.name : PROVIDER_NAMES[p]}
        </option>
      ))}
    </select>
  );
}

function KeyWarning({ provider }: { provider: ProviderId }) {
  const { t } = useTranslation();
  const { keys, openSettings } = useApp();
  if (provider === "compatible" || keys[provider]) return null;
  return (
    <div className="callout warn small">
      <span>{t("run.missingKey", { provider: PROVIDER_NAMES[provider] })}</span>
      <button onClick={() => openSettings("providers")}>{t("common.openSettings")}</button>
    </div>
  );
}

export default function RunSheet(props: { ids: string[]; mode: RunMode; projects: ProjectMeta[]; onClose: () => void }) {
  const { t } = useTranslation();
  const { settings, uiLang, keys, saveSettings } = useApp();
  const { mode } = props;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && props.onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props]);
  const project = props.ids.length === 1 ? props.projects.find((p) => p.id === props.ids[0]) : undefined;
  const existing = Object.keys(project?.summaries ?? {});
  const hasTranscript = props.ids.some((id) => props.projects.find((p) => p.id === id)?.transcript);
  const again = mode === "again";

  // Re-processing reuses the transcript unless asked: re-transcribing costs more and replaces it.
  const [doTranscribe, setDoTranscribe] = useState(mode === "full" || mode === "transcribe" || (again && !hasTranscript));
  const [tProvider, setTProvider] = useState<ProviderId>(settings.transcribe.provider);
  const [tModel, setTModel] = useState(settings.transcribe.model);
  const [language, setLanguage] = useState(settings.language);
  const [diarize, setDiarize] = useState(settings.diarize);

  const [doOptimize, setDoOptimize] = useState(mode === "optimize" || again || (mode === "full" && settings.autoOptimize));
  const [oProvider, setOProvider] = useState<ProviderId>(settings.optimize.provider);
  const [oModel, setOModel] = useState(settings.optimize.model);
  const [style, setStyle] = useState(settings.optimizeStyle);

  const [doSummary, setDoSummary] = useState(mode === "summary" || mode === "addLanguage" || again || (mode === "full" && settings.autoSummarize));
  const [sProvider, setSProvider] = useState<ProviderId>(settings.summarize.provider);
  const [sModel, setSModel] = useState(settings.summarize.model);
  const [template, setTemplate] = useState(settings.summaryTemplate);
  const [languages, setLanguages] = useState<string[]>(mode === "addLanguage" ? [] : (mode === "summary" || again) && existing.length ? existing : defaultSummaryLanguages(settings, uiLang));

  const [dontAsk, setDontAsk] = useState(false);
  const [saveDefaults, setSaveDefaults] = useState(false);
  const [error, setError] = useState<ErrorInfo | null>(null);
  const [starting, setStarting] = useState(false);

  const pickProvider = (p: ProviderId, step: "transcribe" | "optimize" | "summarize", setP: (p: ProviderId) => void, setM: (m: string) => void) => {
    setP(p);
    const saved = settings[step];
    setM(saved.provider === p ? saved.model : step === "transcribe" ? DEFAULT_STT_MODEL[p] : DEFAULT_CHAT_MODEL[p]);
  };

  const toggleDiarize = (on: boolean) => {
    setDiarize(on);
    if (tProvider === "openai") {
      if (on && !tModel.includes("diarize")) setTModel("gpt-4o-transcribe-diarize");
      if (!on && tModel.includes("diarize")) setTModel(settings.transcribe.model.includes("diarize") ? DEFAULT_STT_MODEL.openai : settings.transcribe.model);
    }
  };

  const hasKey = (p: ProviderId) => p === "compatible" || keys[p];
  const showTranscribe = doTranscribe || again;
  const showOptimize = mode !== "summary" && mode !== "addLanguage";
  const showSummary = true;
  const problems = [
    doTranscribe && !hasKey(tProvider),
    doOptimize && !hasKey(oProvider),
    doSummary && !hasKey(sProvider),
    doSummary && languages.length === 0,
    doTranscribe && !tModel.trim(),
    doOptimize && !oModel.trim(),
    doSummary && !sModel.trim(),
  ].some(Boolean);

  const start = async () => {
    setStarting(true);
    setError(null);
    const req: RunRequest = {
      transcribe: doTranscribe ? { provider: tProvider, model: tModel.trim(), language, diarize } : null,
      optimize: doOptimize ? { provider: oProvider, model: oModel.trim(), style } : null,
      summaries: doSummary ? { provider: sProvider, model: sModel.trim(), template, languages } : null,
    };
    try {
      for (const id of props.ids) await api.runProject(id, req);
      if (saveDefaults || dontAsk) {
        const next = { ...settings };
        if (doTranscribe) Object.assign(next, { transcribe: { provider: tProvider, model: tModel.trim() }, language, diarize });
        if (doOptimize) Object.assign(next, { optimize: { provider: oProvider, model: oModel.trim() }, optimizeStyle: style });
        if (doSummary) Object.assign(next, { summarize: { provider: sProvider, model: sModel.trim() }, summaryTemplate: template });
        if (doSummary && mode !== "addLanguage") next.summaryLanguages = languages;
        if (mode === "full") Object.assign(next, { autoOptimize: doOptimize, autoSummarize: doSummary });
        if (dontAsk) next.askBeforeRun = false;
        await saveSettings(next);
      }
      props.onClose();
    } catch (e) {
      setError(toError(e));
    } finally {
      setStarting(false);
    }
  };

  const titleKey = again ? t("run.titleAgain") : props.ids.length > 1 ? t("run.titleMany", { n: props.ids.length }) : t("run.title");

  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && props.onClose()}>
      <div className="modal run-sheet" role="dialog">
        <h3>{titleKey}</h3>

        {showTranscribe && (
          <section className="sheet-section">
            <h4>
              <label className="check">
                {again && <input type="checkbox" checked={doTranscribe} onChange={(e) => setDoTranscribe(e.target.checked)} />}
                {t("run.transcription")}
              </label>
            </h4>
            {again && !doTranscribe && <p className="muted small">{t("run.reuseTranscript")}</p>}
            {doTranscribe && hasTranscript && mode !== "full" && <p className="muted small">{t("run.replacesTranscript")}</p>}
            {doTranscribe && (<>
            <div className="grid2">
              <label>{t("common.provider")}</label>
              <ProviderSelect value={tProvider} options={STT_PROVIDERS} onChange={(p) => pickProvider(p, "transcribe", setTProvider, setTModel)} />
              <label>{t("common.model")}</label>
              <ModelPicker provider={tProvider} kind="stt" value={tModel} onChange={setTModel} />
              <label>{t("run.spokenLanguage")}</label>
              <select value={language} onChange={(e) => setLanguage(e.target.value)}>
                {SPOKEN_LANGUAGES.map((l) => <option key={l} value={l}>{t(`spoken.${l}`)}</option>)}
              </select>
              <label>{t("run.speakers")}</label>
              <label className="check">
                <input type="checkbox" checked={diarize} onChange={(e) => toggleDiarize(e.target.checked)} />
                <span className="muted small">{t("run.speakersHint")}</span>
              </label>
            </div>
            <KeyWarning provider={tProvider} />
            </>)}
          </section>
        )}

        {showOptimize && (
          <section className="sheet-section">
            <h4>
              <label className="check">
                {mode !== "optimize" && <input type="checkbox" checked={doOptimize} onChange={(e) => setDoOptimize(e.target.checked)} />}
                {t("run.optimize")}
              </label>
            </h4>
            {doOptimize && (
              <>
                <div className="segmented">
                  {OPTIMIZE_STYLES.map((s) => (
                    <button key={s} className={style === s ? "on" : ""} onClick={() => setStyle(s)} title={t(`styles.${s}Hint`)}>
                      {t(`styles.${s}`)}
                    </button>
                  ))}
                </div>
                <p className="muted small">{t(`styles.${style}Hint`)}</p>
                <div className="grid2">
                  <label>{t("common.provider")}</label>
                  <ProviderSelect value={oProvider} options={CHAT_PROVIDERS} onChange={(p) => pickProvider(p, "optimize", setOProvider, setOModel)} />
                  <label>{t("common.model")}</label>
                  <ModelPicker provider={oProvider} kind="chat" value={oModel} onChange={setOModel} />
                </div>
                <KeyWarning provider={oProvider} />
              </>
            )}
          </section>
        )}

        {showSummary && (
          <section className="sheet-section">
            <h4>
              <label className="check">
                {mode !== "summary" && mode !== "addLanguage" && (
                  <input type="checkbox" checked={doSummary} onChange={(e) => setDoSummary(e.target.checked)} />
                )}
                {t("run.summary")}
              </label>
            </h4>
            {doSummary && (
              <>
                <div className="grid2">
                  <label>{t("run.languages")}</label>
                  <LanguageChips value={languages} onChange={setLanguages} exclude={mode === "addLanguage" ? existing : undefined} />
                  <label>{t("run.template")}</label>
                  <select value={template} onChange={(e) => setTemplate(e.target.value)}>
                    {BUILTIN_TEMPLATES.map((tp) => <option key={tp} value={tp}>{t(`templates.${tp}`)}</option>)}
                    {settings.customTemplates.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                  </select>
                  <label>{t("common.provider")}</label>
                  <ProviderSelect value={sProvider} options={CHAT_PROVIDERS} onChange={(p) => pickProvider(p, "summarize", setSProvider, setSModel)} />
                  <label>{t("common.model")}</label>
                  <ModelPicker provider={sProvider} kind="chat" value={sModel} onChange={setSModel} />
                </div>
                {languages.length === 0 && <p className="warn-text small">{t("run.chooseLanguage")}</p>}
                <KeyWarning provider={sProvider} />
              </>
            )}
          </section>
        )}

        {error && <ErrorBox error={error} />}

        <footer className="sheet-footer">
          <div className="col">
            {mode === "full" && (
              <label className="check small"><input type="checkbox" checked={dontAsk} onChange={(e) => setDontAsk(e.target.checked)} />{t("run.dontAsk")}</label>
            )}
            {mode !== "full" && (
              <label className="check small"><input type="checkbox" checked={saveDefaults} onChange={(e) => setSaveDefaults(e.target.checked)} />{t("run.saveDefaults")}</label>
            )}
          </div>
          <div className="row gap">
            <button onClick={props.onClose}>{t("common.cancel")}</button>
            <button className="primary" disabled={problems || starting || (!doTranscribe && !doOptimize && !doSummary)} onClick={start}>
              {t("common.start")}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
