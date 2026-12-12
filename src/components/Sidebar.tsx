import { useMemo, useState } from "react";
import { Menu } from "@tauri-apps/api/menu";
import { useTranslation } from "react-i18next";
import type { ProjectMeta } from "../api";
import { formatDuration } from "../markdown";
import { missingKey, useApp } from "../context";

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
  onDelete: (p: ProjectMeta) => void;
}) {
  const { t, i18n } = useTranslation();
  const { settings, keys, openSettings, openRunSheet } = useApp();
  const needsKey = missingKey(settings, keys);
  const [q, setQ] = useState("");

  const showContextMenu = async (e: React.MouseEvent, p: ProjectMeta) => {
    e.preventDefault();
    props.onSelect(p.id);
    const busy = p.status === "running" || p.status === "queued";
    const menu = await Menu.new({
      items: [
        { id: "again", text: t("project.processAgain"), enabled: !busy, action: () => openRunSheet([p.id], "again") },
        { item: "Separator" },
        { id: "delete", text: t("sidebar.deleteRecording"), enabled: !busy, action: () => props.onDelete(p) },
      ],
    });
    await menu.popup();
  };
  const groups = useMemo(() => {
    const filtered = props.projects.filter((p) => !q || p.title.toLowerCase().includes(q.toLowerCase()));
    const out: Record<string, ProjectMeta[]> = { today: [], yesterday: [], earlier: [] };
    for (const p of filtered) out[dayBucket(p.createdAt)].push(p);
    return out;
  }, [props.projects, q]);

  return (
    <aside className="sidebar">
      <div className="sidebar-top" data-tauri-drag-region>
        <button
          className={`icon gear${needsKey ? " attention" : ""}`}
          title={needsKey ? t("welcome.needKey") : t("settings.title")}
          aria-label={t("settings.title")}
          onClick={() => openSettings(needsKey ? "providers" : "general")}
        >
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15a1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06A1.65 1.65 0 0 0 9 4.6a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06A1.65 1.65 0 0 0 19.4 9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
        </button>
      </div>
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
                  onContextMenu={(e) => showContextMenu(e, p)}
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
