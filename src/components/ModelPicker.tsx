import { useEffect, useId, useState } from "react";
import { api, type ProviderId } from "../api";
import { SUGGESTED_STT } from "../constants";
import { useApp } from "../context";

const cache = new Map<string, string[]>();

/** A free-text model field with suggestions fetched live from the provider. */
export default function ModelPicker(props: { provider: ProviderId; kind: "chat" | "stt"; value: string; onChange: (v: string) => void }) {
  const id = useId();
  const { keys, settings } = useApp();
  const cacheKey = `${props.provider}:${props.kind}:${settings.providers[props.provider].baseUrl}`;
  const [models, setModels] = useState<string[]>(cache.get(cacheKey) ?? []);

  useEffect(() => {
    if (cache.has(cacheKey)) {
      setModels(cache.get(cacheKey)!);
      return;
    }
    if (!keys[props.provider] && props.provider !== "compatible") return;
    let alive = true;
    api.listModels(props.provider, props.kind)
      .then((m) => {
        cache.set(cacheKey, m);
        if (alive) setModels(m);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [cacheKey, keys, props.provider, props.kind]);

  const suggestions = Array.from(new Set([...(props.kind === "stt" ? SUGGESTED_STT[props.provider] : []), ...models]));
  return (
    <>
      <input className="model-input" list={id} value={props.value} spellCheck={false} onChange={(e) => props.onChange(e.target.value)} />
      <datalist id={id}>
        {suggestions.map((m) => <option key={m} value={m} />)}
      </datalist>
    </>
  );
}

export function clearModelCache() {
  cache.clear();
}
