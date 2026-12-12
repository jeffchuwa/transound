import { useState } from "react";
import { useTranslation } from "react-i18next";
import { SUMMARY_LANGUAGES, languageName } from "../constants";

export default function LanguageChips(props: { value: string[]; onChange: (v: string[]) => void; exclude?: string[] }) {
  const { t } = useTranslation();
  const [other, setOther] = useState("");
  const toggle = (code: string) =>
    props.onChange(props.value.includes(code) ? props.value.filter((c) => c !== code) : [...props.value, code]);
  const customs = props.value.filter((c) => !SUMMARY_LANGUAGES.some((l) => l.code === c));
  const addOther = () => {
    const v = other.trim();
    if (v && !props.value.includes(v)) props.onChange([...props.value, v]);
    setOther("");
  };
  return (
    <div className="chips">
      {[...SUMMARY_LANGUAGES.map((l) => l.code), ...customs]
        .filter((c) => !props.exclude?.includes(c))
        .map((code) => (
          <button key={code} type="button" className={`chip ${props.value.includes(code) ? "on" : ""}`} onClick={() => toggle(code)}>
            {languageName(code)}
          </button>
        ))}
      <input
        className="chip-input"
        placeholder={t("run.otherLanguage")}
        value={other}
        onChange={(e) => setOther(e.target.value)}
        onKeyDown={(e) => e.key === "Enter" && (e.preventDefault(), addOther())}
        onBlur={addOther}
      />
    </div>
  );
}
