import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "./locales/en.json";
import zh from "./locales/zh-Hans.json";
import type { ErrorInfo } from "./api";

i18n.use(initReactI18next).init({
  resources: { en: { translation: en }, "zh-Hans": { translation: zh } },
  lng: "en",
  fallbackLng: "en",
  interpolation: { escapeValue: false },
});

export default i18n;

/** Localized title + hint for an error code (unknown codes fall back to a generic message). */
export function describeError(e: ErrorInfo): { title: string; hint: string; detail: string } {
  const base = i18n.exists(`errors.${e.code}.title`) ? e.code : "unknown";
  return {
    title: i18n.t(`errors.${base}.title`),
    hint: i18n.t(`errors.${base}.hint`),
    detail: base === e.code && ["no_key", "cancelled", "busy", "no_transcript"].includes(e.code) ? "" : e.message,
  };
}
