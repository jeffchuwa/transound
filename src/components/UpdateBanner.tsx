import { useTranslation } from "react-i18next";
import type { UpdateState } from "../updater";

export default function UpdateBanner(props: { state: UpdateState; busy: boolean; onInstall: () => void; onRelaunch: () => void; onLater: () => void }) {
  const { t } = useTranslation();
  const s = props.state;
  if (s.kind === "error") {
    return (
      <div className="banner error">
        <span>{t("update.failed", { msg: s.message })}</span>
        <button onClick={props.onLater}>{t("common.close")}</button>
      </div>
    );
  }
  if (s.kind === "installed") {
    return (
      <div className="banner">
        <span><strong>{t("update.installed", { v: s.version })}</strong></span>
        {props.busy ? (
          <span className="muted">{t("update.restartLater")}</span>
        ) : (
          <span className="row gap">
            <button onClick={props.onLater}>{t("update.later")}</button>
            <button className="primary" onClick={props.onRelaunch}>{t("update.restart")}</button>
          </span>
        )}
      </div>
    );
  }
  if (s.kind !== "available" && s.kind !== "downloading") return null;
  return (
    <div className="banner">
      <span>
        <strong>{t("update.available", { v: s.update.version })}</strong>{" "}
        {s.update.body && (
          <details className="inline">
            <summary>{t("update.notes")}</summary>
            <div className="notes">{s.update.body}</div>
          </details>
        )}
      </span>
      {s.kind === "downloading" ? (
        <span className="muted">{t("update.downloading", { p: s.percent })}</span>
      ) : props.busy ? (
        <span className="muted">{t("update.busy")}</span>
      ) : (
        <span className="row gap">
          <button onClick={props.onLater}>{t("update.later")}</button>
          <button className="primary" onClick={props.onInstall}>{t("update.install")}</button>
        </span>
      )}
    </div>
  );
}
