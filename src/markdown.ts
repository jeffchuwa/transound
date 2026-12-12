import { marked } from "marked";
import DOMPurify from "dompurify";

const TS = /\[(\d{1,2}):(\d{2})(?::(\d{2}))?\]/g;

function toSeconds(a: string, b: string, c?: string): number {
  return c !== undefined ? +a * 3600 + +b * 60 + +c : +a * 60 + +b;
}

/** Markdown → sanitized HTML; [hh:mm:ss] timestamps become clickable links. */
export function renderMarkdown(md: string): string {
  const withTs = md.replace(TS, (m, a, b, c) => `<a href="#" class="ts" data-t="${toSeconds(a, b, c)}">${m}</a>`);
  const html = marked.parse(withTs, { async: false, breaks: true, gfm: true }) as string;
  return DOMPurify.sanitize(html, { ADD_ATTR: ["data-t"] });
}

export function formatDuration(sec: number | null | undefined): string {
  if (!sec && sec !== 0) return "–";
  const s = Math.round(sec);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}` : `${m}:${String(r).padStart(2, "0")}`;
}

export function formatBytes(n: number): string {
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}
