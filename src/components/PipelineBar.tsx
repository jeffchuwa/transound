import { useTranslation } from "react-i18next";
import type { ProjectMeta, StepState } from "../api";
import { languageName } from "../constants";

function Step({ label, s }: { label: string; s: StepState }) {
  const { t } = useTranslation();
  const icon = { done: "✓", error: "!", cancelled: "■", skipped: "–", running: "", queued: "…", idle: "" }[s.status] ?? "";
  return (
    <div className={`step step-${s.status}`} title={t(`status.${s.status}`, { defaultValue: s.status })}>
      <span className="step-icon">{s.status === "running" ? <span className="spinner" /> : icon}</span>
      <span>{label}</span>
      {s.status === "running" && s.progress > 0 && s.progress < 1 && <span className="muted small">{Math.round(s.progress * 100)}%</span>}
      {s.status === "running" && s.detail && <span className="muted small">{s.detail}</span>}
    </div>
  );
}

export default function PipelineBar({ meta }: { meta: ProjectMeta }) {
  const { t } = useTranslation();
  const st = meta.steps;
  const visible = (s: StepState) => s.status && s.status !== "idle";
  const summaries = Object.entries(st.summaries).filter(([, s]) => visible(s));
  if (!visible(st.prepare) && !visible(st.transcribe) && !visible(st.optimize) && !summaries.length) return null;
  return (
    <div className="pipeline">
      {visible(st.prepare) && <Step label={t("steps.prepare")} s={st.prepare} />}
      {visible(st.transcribe) && <Step label={t("steps.transcribe")} s={st.transcribe} />}
      {visible(st.optimize) && <Step label={t("steps.optimize")} s={st.optimize} />}
      {summaries.map(([lang, s]) => (
        <Step key={lang} label={`${t("steps.summary")} · ${languageName(lang)}`} s={s} />
      ))}
    </div>
  );
}
