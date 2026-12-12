import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { renderMarkdown } from "../markdown";

/** Shows Markdown (streamed live while generating), with an edit mode. */
export default function DocView(props: {
  text: string | null;
  live?: string;
  generating: boolean;
  editable: boolean;
  onSave: (text: string) => Promise<void>;
  onSeek: (sec: number) => void;
  empty: React.ReactNode;
  toolbar?: React.ReactNode;
}) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const [copied, setCopied] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const shown = props.generating && props.live !== undefined ? props.live : props.text;
  const html = useMemo(() => (shown ? renderMarkdown(shown) : ""), [shown]);

  useEffect(() => {
    // Follow the end of the text while it streams in.
    if (props.generating && scrollRef.current) {
      const el = scrollRef.current;
      if (el.scrollHeight - el.scrollTop - el.clientHeight < 200) el.scrollTop = el.scrollHeight;
    }
  }, [html, props.generating]);

  const onClick = (e: React.MouseEvent) => {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    if (a.classList.contains("ts")) props.onSeek(Number(a.dataset.t));
    else if (/^https?:/.test(a.getAttribute("href") ?? "")) openUrl(a.getAttribute("href")!);
  };

  const copy = async () => {
    if (!shown) return;
    try {
      await navigator.clipboard.writeText(shown);
    } catch {
      const ta = document.createElement("textarea");
      ta.value = shown;
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      ta.remove();
    }
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  if (editing) {
    return (
      <div className="doc">
        <div className="doc-toolbar">
          <span className="muted small">{t("project.editHint")}</span>
          <span className="spacer" />
          <button onClick={() => setEditing(false)}>{t("common.cancel")}</button>
          <button className="primary" onClick={async () => { await props.onSave(draft); setEditing(false); }}>{t("common.save")}</button>
        </div>
        <textarea className="editor" value={draft} onChange={(e) => setDraft(e.target.value)} autoFocus />
      </div>
    );
  }

  return (
    <div className="doc">
      <div className="doc-toolbar">
        {props.toolbar}
        {props.generating && <span className="muted small"><span className="spinner" /> {t("project.generating")}</span>}
        <span className="spacer" />
        {shown && <button onClick={copy}>{copied ? t("common.copied") : t("common.copy")}</button>}
        {props.editable && props.text !== null && !props.generating && (
          <button onClick={() => { setDraft(props.text ?? ""); setEditing(true); }}>{t("common.edit")}</button>
        )}
      </div>
      <div className="doc-scroll" ref={scrollRef}>
        {shown ? (
          <article className="markdown print-area" onClick={onClick} dangerouslySetInnerHTML={{ __html: html }} />
        ) : (
          <div className="doc-empty">{props.empty}</div>
        )}
      </div>
    </div>
  );
}
