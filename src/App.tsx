import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { api, toError, type Bootstrap, type ProjectData, type ProjectMeta, type ProviderId, type Settings } from "./api";
import i18n, { describeError } from "./i18n";
import { AppContext, defaultRequest, missingKey, type AppContextValue, type RunMode, type SettingsTab } from "./context";
import { AUDIO_EXTENSIONS } from "./constants";
import { checkForUpdate, installUpdate, relaunchApp, type UpdateState } from "./updater";
import Sidebar from "./components/Sidebar";
import ProjectView from "./components/ProjectView";
import Welcome from "./components/Welcome";
import RunSheet from "./components/RunSheet";
import SettingsDialog from "./components/Settings";
import UpdateBanner from "./components/UpdateBanner";

interface Toast { msg: string; action?: { label: string; run: () => void } }

export default function App() {
  const { t } = useTranslation();
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [keys, setKeys] = useState<Record<ProviderId, boolean> | null>(null);
  const [projects, setProjects] = useState<ProjectMeta[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [project, setProject] = useState<ProjectData | null>(null);
  const [live, setLive] = useState<Record<string, string>>({});
  const [runSheet, setRunSheet] = useState<{ ids: string[]; mode: RunMode } | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab | null>(null);
  const [dropActive, setDropActive] = useState(false);
  const [update, setUpdate] = useState<UpdateState>({ kind: "idle" });
  const [bannerHidden, setBannerHidden] = useState(false);
  const [toast, setToast] = useState<Toast | null>(null);
  const selectedRef = useRef<string | null>(null);
  const settingsRef = useRef<Settings | null>(null);
  selectedRef.current = selectedId;
  settingsRef.current = settings;
  const keysRef = useRef<Record<ProviderId, boolean> | null>(null);
  keysRef.current = keys;

  const uiLang: "en" | "zh-Hans" = useMemo(() => {
    if (!settings || !boot) return "en";
    return settings.uiLanguage === "system" ? boot.systemLang : settings.uiLanguage;
  }, [settings, boot]);

  useEffect(() => {
    i18n.changeLanguage(uiLang);
    document.documentElement.lang = uiLang;
  }, [uiLang]);

  useEffect(() => {
    if (settings) document.documentElement.dataset.theme = settings.theme;
  }, [settings?.theme]);

  const showToast = useCallback((msg: string, action?: Toast["action"]) => {
    setToast({ msg, action });
    window.setTimeout(() => setToast((cur) => (cur?.msg === msg ? null : cur)), 6000);
  }, []);

  const reloadProject = useCallback(async (id: string) => {
    try {
      const data = await api.getProject(id);
      if (selectedRef.current === id) setProject(data);
    } catch {
      if (selectedRef.current === id) setProject(null);
    }
  }, []);

  const refreshList = useCallback(async () => setProjects(await api.listProjects()), []);

  // Load the selected project.
  useEffect(() => {
    setLive({});
    if (selectedId) reloadProject(selectedId);
    else setProject(null);
  }, [selectedId, reloadProject]);

  const startImport = useCallback(async (paths: string[]) => {
    const audio = paths.filter((p) => AUDIO_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""));
    if (!audio.length) {
      showToast(describeError({ code: "unsupported_audio", message: "" }).title);
      return;
    }
    try {
      const created = await api.importFiles(audio);
      await refreshList();
      if (!created.length) return;
      setSelectedId(created[0].id);
      const s = settingsRef.current!;
      const ids = created.map((m) => m.id);
      if (s.askBeforeRun) {
        setRunSheet({ ids, mode: "full" });
      } else {
        const lang = s.uiLanguage === "system" ? (await api.bootstrap()).systemLang : s.uiLanguage;
        for (const id of ids) {
          await api.runProject(id, defaultRequest(s, lang)).catch((e) => showToast(describeError(toError(e)).title));
        }
      }
    } catch (e) {
      showToast(describeError(toError(e)).title);
    }
  }, [refreshList, showToast]);

  const chooseFiles = useCallback(async () => {
    const picked = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO_EXTENSIONS }] });
    if (picked) startImport(Array.isArray(picked) ? picked : [picked]);
  }, [startImport]);

  // Bootstrap + event subscriptions.
  useEffect(() => {
    let unsubs: (() => void)[] = [];
    let disposed = false;
    (async () => {
      const b = await api.bootstrap();
      if (disposed) return;
      setBoot(b);
      setSettings(b.settings);
      setKeys(b.keys);
      const list = await api.listProjects();
      setProjects(list);
      if (list.length) setSelectedId(list[0].id);

      unsubs.push(await listen<ProjectMeta>("project-changed", (e) => {
        const meta = e.payload;
        setProjects((ps) => {
          const i = ps.findIndex((p) => p.id === meta.id);
          if (i < 0) return [meta, ...ps];
          const copy = ps.slice();
          copy[i] = meta;
          return copy;
        });
        if (meta.id !== selectedRef.current) return;
        setProject((prev) => {
          if (!prev) return prev;
          const sig = (m: ProjectMeta) =>
            JSON.stringify([m.transcript?.createdAt, m.optimized.current, Object.entries(m.summaries).map(([k, v]) => [k, v.current]), m.durationSec]);
          if (sig(prev.meta) !== sig(meta)) reloadProject(meta.id);
          return { ...prev, meta };
        });
        // Drop streamed text once its step is no longer running.
        setLive((l) => {
          const next = { ...l };
          if (meta.steps.optimize.status !== "running") delete next["optimized"];
          for (const k of Object.keys(next)) {
            if (k.startsWith("summary:") && meta.steps.summaries[k.slice(8)]?.status !== "running") delete next[k];
          }
          return next;
        });
      }));
      unsubs.push(await listen<{ projectId: string; target: string; text: string }>("stream", (e) => {
        if (e.payload.projectId === selectedRef.current) setLive((l) => ({ ...l, [e.payload.target]: e.payload.text }));
      }));
      unsubs.push(await listen<string[]>("open-files", (e) => startImport(e.payload)));
      unsubs.push(await listen<string>("menu", (e) => {
        if (e.payload === "open") chooseFiles();
        else if (e.payload === "settings") {
          const s = settingsRef.current, k = keysRef.current;
          setSettingsTab(s && k && missingKey(s, k) ? "providers" : "general");
        }
        else if (e.payload === "about") setSettingsTab("updates");
        else if (e.payload === "check_updates") {
          setSettingsTab("updates");
          runUpdateCheck(true);
        }
      }));
      unsubs.push(await getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === "enter" || e.payload.type === "over") setDropActive(true);
        else if (e.payload.type === "leave") setDropActive(false);
        else if (e.payload.type === "drop") {
          setDropActive(false);
          startImport(e.payload.paths);
        }
      }));
      const pending = await api.uiReady();
      if (pending.length) startImport(pending);
    })();
    return () => {
      disposed = true;
      unsubs.forEach((u) => u());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const runUpdateCheck = useCallback(async (manual = false) => {
    setUpdate({ kind: "checking" });
    try {
      const u = await checkForUpdate();
      if (u) {
        setUpdate({ kind: "available", update: u });
        setBannerHidden(false);
      } else setUpdate({ kind: "none" });
    } catch (e) {
      setUpdate(manual ? { kind: "error", message: String(e) } : { kind: "idle" });
    }
  }, []);

  // Automatic update checks: shortly after launch, then daily.
  useEffect(() => {
    if (!settings?.autoCheckUpdates) return;
    const first = window.setTimeout(() => runUpdateCheck(false), 4000);
    const daily = window.setInterval(() => runUpdateCheck(false), 24 * 3600 * 1000);
    return () => {
      window.clearTimeout(first);
      window.clearInterval(daily);
    };
  }, [settings?.autoCheckUpdates, runUpdateCheck]);

  const busy = projects.some((p) => p.status === "queued" || p.status === "running");

  const download = useCallback(async (relaunchAfter: boolean) => {
    if (update.kind !== "available") return;
    const u = update.update;
    setUpdate({ kind: "downloading", update: u, percent: 0 });
    try {
      await installUpdate(u, (p) => setUpdate({ kind: "downloading", update: u, percent: p }));
      if (relaunchAfter) await relaunchApp();
      else setUpdate({ kind: "installed", version: u.version });
    } catch (e) {
      setUpdate({ kind: "error", message: String(e) });
    }
  }, [update]);
  const doInstall = useCallback(() => download(true), [download]);

  // Automatic install: once an update is found and nothing is processing, install it in the
  // background. It takes effect on the next launch; the banner offers to restart now.
  const autoTried = useRef<string | null>(null);
  useEffect(() => {
    if (update.kind !== "available" || busy || !settings?.autoInstallUpdates) return;
    if (autoTried.current === update.update.version) return; // a failed attempt isn't retried until next launch
    autoTried.current = update.update.version;
    download(false);
  }, [update, busy, settings?.autoInstallUpdates, download]);

  const deleteProject = useCallback(async (meta: ProjectMeta) => {
    if (!(await ask(t("project.deleteConfirm", { title: meta.title }), { kind: "warning", okLabel: t("common.delete"), cancelLabel: t("common.cancel") }))) return false;
    try {
      await api.deleteProject(meta.id);
      if (selectedRef.current === meta.id) setSelectedId(null);
      setRunSheet((r) => (r && r.ids.includes(meta.id) ? null : r));
      await refreshList();
      return true;
    } catch (e) {
      showToast(describeError(toError(e)).title);
      return false;
    }
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [t]);

  if (!boot || !settings || !keys) return <div className="boot" />;

  const ctx: AppContextValue = {
    boot,
    settings,
    uiLang,
    keys,
    saveSettings: async (s) => {
      setSettings(s);
      await api.saveSettings(s);
    },
    setKeys,
    openSettings: (tab = "general") => setSettingsTab(tab),
    openRunSheet: (ids, mode) => setRunSheet({ ids, mode }),
    deleteProject,
    toast: showToast,
  };

  const selected = project && project.meta.id === selectedId ? project : null;

  return (
    <AppContext.Provider value={ctx}>
      <div className="app">
        <Sidebar
          projects={projects}
          selectedId={selectedId}
          onSelect={setSelectedId}
          onChoose={chooseFiles}
          onDelete={deleteProject}
        />
        <main className="main">
          <div className="titlebar-drag" data-tauri-drag-region />
          {update.kind !== "idle" && update.kind !== "none" && update.kind !== "checking" && !bannerHidden && (
            <UpdateBanner state={update} busy={busy} onInstall={doInstall} onRelaunch={relaunchApp} onLater={() => setBannerHidden(true)} />
          )}
          {selected ? (
            <ProjectView
              key={selected.meta.id}
              data={selected}
              live={live}
              onRenamed={(m) => setProjects((ps) => ps.map((p) => (p.id === m.id ? m : p)))}
              onReload={() => reloadProject(selected.meta.id)}
            />
          ) : (
            <Welcome onChoose={chooseFiles} />
          )}
        </main>
        {dropActive && (
          <div className="drop-overlay">
            <div className="drop-card">{t("sidebar.drop")}</div>
          </div>
        )}
        {runSheet && <RunSheet ids={runSheet.ids} mode={runSheet.mode} projects={projects} onClose={() => setRunSheet(null)} />}
        {settingsTab && (
          <SettingsDialog
            tab={settingsTab}
            onTab={setSettingsTab}
            onClose={() => setSettingsTab(null)}
            update={update}
            onCheckUpdate={() => runUpdateCheck(true)}
            onInstall={doInstall}
            busy={busy}
          />
        )}
        {toast && (
          <div className="toast">
            <span>{toast.msg}</span>
            {toast.action && (
              <button className="link" onClick={() => { toast.action!.run(); setToast(null); }}>
                {toast.action.label}
              </button>
            )}
          </div>
        )}
      </div>
    </AppContext.Provider>
  );
}
