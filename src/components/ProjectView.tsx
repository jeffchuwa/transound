import { useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { convertFileSrc } from "@tauri-apps/api/core";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { api, toError, type ArtifactKind, type ProjectData, type ProjectMeta, type RunRequest } from "../api";
import { useApp } from "../context";
import { describeError } from "../i18n";
import { languageName, PROVIDER_NAMES } from "../constants";
import type { ProviderId, Settings } from "../api";
import { formatBytes, formatDuration } from "../markdown";
import PipelineBar from "./PipelineBar";
import DocView from "./DocView";
import ErrorBox from "./ErrorBox";
import Menu, { type MenuItem } from "./Menu";
import { FolderIcon, TrashIcon } from "./Icons";

/** What to re-run after a failure: only the steps that didn't finish. A step that failed
 *  because its model doesn't exist would fail again, so it retries with today's default model. */
function retryRequest(meta: ProjectMeta, settings: Settings): RunRequest | null {
  const r = meta.lastRun;
  if (!r) return null;
  const st = meta.steps;
  const gone = (s?: { error?: { code: string } | null }) => s?.error?.code === "model_not_found";
  const langs = r.summaries ? r.summaries.languages.filter((l) => st.summaries[l]?.status !== "done") : [];
  const summariesGone = langs.some((l) => gone(st.summaries[l]));
  const req: RunRequest = {
    transcribe: r.transcribe && (st.transcribe.status !== "done" || !meta.transcript)
      ? (gone(st.transcribe) ? { ...r.transcribe, ...settings.transcribe } : r.transcribe)
      : null,
    optimize: r.optimize && st.optimize.status !== "done"
      ? (gone(st.optimize) ? { ...r.optimize, ...settings.optimize } : r.optimize)
      : null,
    summaries: r.summaries && langs.length
      ? { ...r.summaries, ...(summariesGone ? settings.summarize : {}), languages: langs }
      : null,
  };
  return req.transcribe || req.optimize || req.summaries ? req : null;
}

function firstError(meta: ProjectMeta) {
  const st = meta.steps;
  return st.prepare.error || st.transcribe.error || st.optimize.error || Object.values(st.summaries).find((s) => s.error)?.error || null;
}

export default function ProjectView(props: {
  data: ProjectData;
  live: Record<string, string>;
  onDeleted: () => void;
  onRenamed: (m: ProjectMeta) => void;
  onReload: () => void;
}) {
  const { t } = useTranslation();
  const { settings, uiLang, openRunSheet, toast } = useApp();
  const providerLabel = (p: string) =>
    p === "compatible" && settings.providers.compatible.name ? settings.providers.compatible.name : PROVIDER_NAMES[p as ProviderId] ?? p;
  const { meta } = props.data;
  const audioRef = useRef<HTMLAudioElement>(null);
  const [renaming, setRenaming] = useState(false);
  const [title, setTitle] = useState(meta.title);
  const running = meta.status === "running" || meta.status === "queued";

  const summaryLangs = useMemo(
    () => Array.from(new Set([...Object.keys(meta.summaries), ...Object.keys(meta.steps.summaries).filter((l) => meta.steps.summaries[l].status !== "idle")])),
    [meta],
  );
  const tabs = ["transcript", "optimized", ...summaryLangs.map((l) => `summary:${l}`)];
  const initialTab = summaryLangs.includes(uiLang) ? `summary:${uiLang}` : summaryLangs[0] ? `summary:${summaryLangs[0]}` : meta.optimized.current ? "optimized" : "transcript";
  const [tab, setTab] = useState(initialTab);
  const activeTab = tabs.includes(tab) ? tab : "transcript";
  const kind: ArtifactKind = activeTab.startsWith("summary:") ? "summary" : (activeTab as ArtifactKind);
  const lang = kind === "summary" ? activeTab.slice(8) : null;

  const seek = (sec: number) => {
    const a = audioRef.current;
    if (!a) return;
    a.currentTime = sec;
    a.play().catch(() => {});
  };

  const err = firstError(meta);
  const retry = retryRequest(meta, settings);
  const usage = meta.usage.reduce(
    (acc, u) => ({ audio: acc.audio + u.audioSec, tokens: acc.tokens + u.inputTokens + u.outputTokens }),
    { audio: 0, tokens: 0 },
  );

  const doRetry = async () => {
    if (!retry) return;
    try {
      await api.runProject(meta.id, retry);
    } catch (e) {
      toast(describeError(toError(e)).title);
    }
  };

  const exportAs = async (format: string) => {
    try {
      if (format === "pdf") {
        await api.printPage();
        return;
      }
      if (format === "bundle") {
        const dir = await open({ directory: true, defaultPath: settings.exportDir ?? undefined });
        if (!dir || Array.isArray(dir)) return;
        const out = await api.exportBundle(meta.id, dir);
        toast(t("export.done"), { label: t("export.show"), run: () => api.revealPath(out) });
        return;
      }
      const suffix = kind === "transcript" ? "" : kind === "optimized" ? " (optimized)" : ` (summary ${lang})`;
      const name = `${meta.title}${suffix}.${format}`.replace(/[/:]/g, "-");
      const path = await save({
        defaultPath: settings.exportDir ? `${settings.exportDir}/${name}` : name,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (!path) return;
      await api.exportFile(meta.id, ["srt", "vtt"].includes(format) ? "transcript" : kind, lang, format, path);
      toast(t("export.done"), { label: t("export.show"), run: () => api.revealPath(path) });
    } catch (e) {
      toast(describeError(toError(e)).title);
    }
  };

  const hasText = kind === "transcript" ? !!props.data.transcript : kind === "optimized" ? !!props.data.optimized : !!(lang && props.data.summaries[lang]);
  const fine = !!meta.transcript?.fineTimestamps;
  const exportItems: MenuItem[] = [
    { label: t("export.md"), onClick: () => exportAs("md"), disabled: !hasText },
    { label: t("export.txt"), onClick: () => exportAs("txt"), disabled: !hasText },
    { label: t("export.docx"), onClick: () => exportAs("docx"), disabled: !hasText },
    { label: t("export.pdf"), onClick: () => exportAs("pdf"), disabled: !hasText },
    { separator: true, label: "", onClick: () => {} },
    { label: t("export.srt"), onClick: () => exportAs("srt"), disabled: !fine },
    { label: t("export.vtt"), onClick: () => exportAs("vtt"), disabled: !fine },
    { separator: true, label: "", onClick: () => {} },
    { label: t("export.bundle"), onClick: () => exportAs("bundle"), disabled: !meta.transcript },
  ];
  const rerunItems: MenuItem[] = [
    { label: t("project.rerunTranscribe"), onClick: () => openRunSheet([meta.id], "transcribe") },
    { label: t("project.rerunOptimize"), onClick: () => openRunSheet([meta.id], "optimize"), disabled: !meta.transcript },
    { label: t("project.rerunSummary"), onClick: () => openRunSheet([meta.id], "summary"), disabled: !meta.transcript },
    { label: t("project.addLanguage"), onClick: () => openRunSheet([meta.id], "addLanguage"), disabled: !meta.transcript },
  ];

  const remove = async () => {
    if (!(await ask(t("project.deleteConfirm", { title: meta.title }), { kind: "warning", okLabel: t("common.delete"), cancelLabel: t("common.cancel") }))) return;
    try {
      await api.deleteProject(meta.id);
      props.onDeleted();
    } catch (e) {
      toast(describeError(toError(e)).title);
    }
  };

  const reveal = async () => api.revealPath(await api.projectDir(meta.id));

  const commitTitle = async () => {
    setRenaming(false);
    if (title.trim() && title !== meta.title) props.onRenamed(await api.renameProject(meta.id, title));
    else setTitle(meta.title);
  };

  const versions = kind === "optimized" ? meta.optimized : lang ? meta.summaries[lang] : undefined;
  const variantLabel = (v: string) => (kind === "optimized" ? t(`styles.${v}`, { defaultValue: v }) : t(`templates.${v}`, { defaultValue: settings.customTemplates.find((c) => c.id === v)?.name ?? v }));
  const versionPicker =
    versions && versions.versions.length > 0 ? (
      <select
        className="version-select"
        value={versions.current ?? ""}
        onChange={async (e) => {
          await api.setVersion(meta.id, kind, lang, Number(e.target.value));
          props.onReload();
        }}
      >
        {versions.versions.map((v) => (
          <option key={v.n} value={v.n}>
            {t("project.version", { n: v.n })} · {v.model} · {variantLabel(v.variant)}
            {v.edited ? ` · ${t("project.edited")}` : ""}
          </option>
        ))}
      </select>
    ) : null;

  const stepFor = kind === "transcript" ? meta.steps.transcribe : kind === "optimized" ? meta.steps.optimize : meta.steps.summaries[lang!];
  const generating = stepFor?.status === "running" || (kind === "transcript" && meta.steps.prepare.status === "running");
  const liveKey = kind === "summary" ? `summary:${lang}` : kind;
  const text = kind === "transcript" ? props.data.transcript : kind === "optimized" ? props.data.optimized : props.data.summaries[lang!] ?? null;

  const empty =
    kind === "optimized" ? (
      <div className="center">
        <p className="muted">{t("project.notYetOptimized")}</p>
        {meta.transcript && !running && <button onClick={() => openRunSheet([meta.id], "optimize")}>{t("project.runOptimize")}</button>}
      </div>
    ) : (
      <p className="muted">{t("project.notYet")}</p>
    );

  return (
    <div className="project">
      <header className="project-header">
        <div className="project-heading">
          {renaming ? (
            <input className="title-input" value={title} autoFocus onChange={(e) => setTitle(e.target.value)} onBlur={commitTitle} onKeyDown={(e) => e.key === "Enter" && commitTitle()} />
          ) : (
            <h2 title={t("project.renameHint")} onClick={() => setRenaming(true)}>{meta.title}</h2>
          )}
          <div className="muted small">
            {formatDuration(meta.durationSec)} · {formatBytes(meta.sourceBytes)} · {meta.sourceName}
          </div>
        </div>
        <div className="row gap">
          {running ? (
            <button onClick={() => api.cancelProject(meta.id)}>{t("project.cancelRun")}</button>
          ) : !meta.transcript && !retry ? (
            <button className="primary" onClick={() => openRunSheet([meta.id], "full")}>{t("project.start")}</button>
          ) : (
            <Menu label={t("project.rerun")} items={rerunItems} />
          )}
          <Menu label={t("project.export")} items={exportItems} />
          <button className="icon" title={t("project.reveal")} onClick={reveal}><FolderIcon /></button>
          <button className="icon" title={t("common.delete")} onClick={remove} disabled={running}><TrashIcon /></button>
        </div>
      </header>

      <PipelineBar meta={meta} />
      {err && !running && <ErrorBox error={err} onRetry={retry ? doRetry : undefined} />}

      {props.data.audioPath && (
        <audio ref={audioRef} className="player" controls preload="metadata" src={convertFileSrc(props.data.audioPath)} />
      )}

      <nav className="tabs">
        {tabs.map((tb) => (
          <button key={tb} className={`tab ${tb === activeTab ? "active" : ""}`} onClick={() => setTab(tb)}>
            {tb.startsWith("summary:") ? `${t("project.tabs.summary")} · ${languageName(tb.slice(8))}` : t(`project.tabs.${tb}`)}
          </button>
        ))}
        {meta.transcript && !running && (
          <button className="tab add" title={t("project.addLanguage")} onClick={() => openRunSheet([meta.id], "addLanguage")}>＋</button>
        )}
      </nav>

      <DocView
        key={activeTab}
        text={text}
        live={props.live[liveKey]}
        generating={!!generating}
        editable={kind === "transcript" ? !!meta.transcript : !!versions?.current}
        onSave={async (txt) => {
          await api.saveText(meta.id, kind, lang, txt);
          props.onReload();
        }}
        onSeek={seek}
        empty={empty}
        toolbar={
          <>
            {versionPicker}
            {kind === "summary" && !running && (
              <button
                className="subtle"
                title={t("project.removeSummary")}
                onClick={async () => {
                  if (await ask(t("project.removeSummaryConfirm", { lang: languageName(lang!) }), { kind: "warning", okLabel: t("common.remove"), cancelLabel: t("common.cancel") })) {
                    await api.removeSummary(meta.id, lang!);
                    setTab("transcript");
                    props.onReload();
                  }
                }}
              >
                ✕
              </button>
            )}
          </>
        }
      />

      {usage.audio + usage.tokens > 0 && (
        <footer className="usage muted small">
          {t("project.usage")}: {usage.audio > 0 ? t("common.minutes", { n: (usage.audio / 60).toFixed(1) }) : ""}
          {usage.audio > 0 && usage.tokens > 0 ? " · " : ""}
          {usage.tokens > 0 ? t("common.tokens", { n: usage.tokens.toLocaleString() }) : ""}
          {meta.transcript && ` · ${providerLabel(meta.transcript.provider)} / ${meta.transcript.model}`}
        </footer>
      )}
    </div>
  );
}
