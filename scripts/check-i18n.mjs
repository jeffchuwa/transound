// Fails if the English and Chinese string files don't have exactly the same keys.
import { readFileSync } from "node:fs";
const load = (f) => JSON.parse(readFileSync(new URL(`../src/locales/${f}`, import.meta.url)));
const keys = (o, p = "") => Object.entries(o).flatMap(([k, v]) => (typeof v === "object" ? keys(v, `${p}${k}.`) : [`${p}${k}`]));
const en = new Set(keys(load("en.json")));
const zh = new Set(keys(load("zh-Hans.json")));
const missingZh = [...en].filter((k) => !zh.has(k));
const missingEn = [...zh].filter((k) => !en.has(k));
if (missingZh.length || missingEn.length) {
  console.error("Missing in zh-Hans:", missingZh, "\nMissing in en:", missingEn);
  process.exit(1);
}
console.log(`i18n OK: ${en.size} keys in both languages`);
