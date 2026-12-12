import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import type { ProjectMeta } from "../api";
import { formatDuration } from "../markdown";

function dayBucket(iso: string): "today" | "yesterday" | "earlier" {
  const d = new Date(iso);
  const now = new Date();
  const start = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  if (d.getTime() >= start) return "today";
  if (d.getTime() >= start - 86400000) return "yesterday";
  return "earlier";
}

export function StatusDot({ status }: { status: string }) {
  return <span className={`dot dot-${status}`} />;
}

export default function Sidebar(props: {
  projects: ProjectMeta[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onChoose: () => void;
}) {
  const { t, i18n } = useTranslation();
  const [q, setQ] = useState("");
  const groups = useMemo(() => {
    const filtered = props.projects.filter((p) => !q || p.title.toLowerCase().includes(q.toLowerCase()));
    const out: Record<string, ProjectMeta[]> = { today: [], yesterday: [], earlier: [] };
    for (const p of filtered) out[dayBucket(p.createdAt)].push(p);
    return out;
  }, [props.projects, q]);

  return (
    <aside className="sidebar">
      <div className="sidebar-top" data-tauri-drag-region />
      <div className="search">
        <input placeholder={t("sidebar.search")} value={q} onChange={(e) => setQ(e.target.value)} />
      </div>
      <div className="project-list">
        {props.projects.length === 0 && <div className="muted pad">{t("sidebar.empty")}</div>}
        {(["today", "yesterday", "earlier"] as const).map((g) =>
          groups[g].length ? (
            <div key={g}>
              <div className="group-label">{t(`sidebar.${g}`)}</div>
              {groups[g].map((p) => (
                <button
                  key={p.id}
                  className={`project-item ${p.id === props.selectedId ? "selected" : ""}`}
                  onClick={() => props.onSelect(p.id)}
                  title={p.sourceName}
                >
                  <StatusDot status={p.status} />
                  <span className="project-title">{p.title}</span>
                  <span className="project-sub">
                    {p.status === "running" || p.status === "queued"
                      ? t(`status.${p.status}`)
                      : `${formatDuration(p.durationSec)} · ${new Date(p.createdAt).toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" })}`}
                  </span>
                </button>
              ))}
            </div>
          ) : null,
        )}
      </div>
      <button className="dropzone" onClick={props.onChoose}>
        <div className="dropzone-icon">＋</div>
        <div>{t("sidebar.drop")}</div>
        <div className="muted small">{t("sidebar.choose")}</div>
      </button>
    </aside>
  );
}
