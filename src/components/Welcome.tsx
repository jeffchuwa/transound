import { useTranslation } from "react-i18next";
import { useApp } from "../context";

export default function Welcome({ onChoose }: { onChoose: () => void }) {
  const { t } = useTranslation();
  const { keys, settings, boot, openSettings } = useApp();
  const needsKey = !keys[settings.transcribe.provider] && settings.transcribe.provider !== "compatible";
  return (
    <div className="welcome">
      <div className="welcome-icon">
        <svg width="64" height="64" viewBox="0 0 64 64" aria-hidden>
          <rect x="6" y="22" width="6" height="20" rx="3" fill="currentColor" opacity=".5" />
          <rect x="18" y="12" width="6" height="40" rx="3" fill="currentColor" opacity=".7" />
          <rect x="30" y="4" width="6" height="56" rx="3" fill="currentColor" />
          <rect x="42" y="14" width="6" height="36" rx="3" fill="currentColor" opacity=".7" />
          <rect x="54" y="24" width="6" height="16" rx="3" fill="currentColor" opacity=".5" />
        </svg>
      </div>
      <h1>{t("welcome.title")}</h1>
      <p className="muted">{t("welcome.body")}</p>
      <button className="primary large" onClick={onChoose}>{t("welcome.choose")}</button>
      <p className="muted small">{t("welcome.formats")}</p>
      {!boot.ffmpeg && <div className="callout error">{t("welcome.noFfmpeg")}</div>}
      {needsKey && (
        <div className="callout">
          <span>{t("welcome.needKey")}</span>
          <button onClick={() => openSettings("providers")}>{t("common.openSettings")}</button>
        </div>
      )}
    </div>
  );
}
