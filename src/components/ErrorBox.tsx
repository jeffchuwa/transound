import { useTranslation } from "react-i18next";
import type { ErrorInfo } from "../api";
import { describeError } from "../i18n";
import { useApp } from "../context";

const SETTINGS_CODES: Record<string, "providers" | "defaults"> = {
  no_key: "providers", invalid_key: "providers", no_base_url: "providers", model_not_found: "defaults",
};

export default function ErrorBox({ error, onRetry }: { error: ErrorInfo; onRetry?: () => void }) {
  const { t } = useTranslation();
  const { openSettings } = useApp();
  const d = describeError(error);
  const tab = SETTINGS_CODES[error.code];
  return (
    <div className="callout error">
      <div>
        <strong>{d.title}</strong>
        {d.hint && <div>{d.hint}</div>}
        {d.detail && <details><summary className="small muted">{error.code}</summary><code className="small">{d.detail}</code></details>}
      </div>
      <div className="row gap">
        {tab && <button onClick={() => openSettings(tab)}>{t("common.openSettings")}</button>}
        {onRetry && <button className="primary" onClick={onRetry}>{t("common.retry")}</button>}
      </div>
    </div>
  );
}
