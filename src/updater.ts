import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "none" }
  | { kind: "available"; update: Update }
  | { kind: "downloading"; update: Update; percent: number }
  | { kind: "installed"; version: string }
  | { kind: "error"; message: string };

export async function checkForUpdate(): Promise<Update | null> {
  return await check();
}

/** Download and install over the current app. The running copy keeps going; the new
 *  version starts on the next launch (or after `relaunchApp`). */
export async function installUpdate(update: Update, onProgress: (p: number) => void): Promise<void> {
  let total = 0;
  let got = 0;
  await update.downloadAndInstall((ev) => {
    if (ev.event === "Started") total = ev.data.contentLength ?? 0;
    if (ev.event === "Progress") {
      got += ev.data.chunkLength;
      if (total > 0) onProgress(Math.round((got / total) * 100));
    }
  });
}

export async function relaunchApp(): Promise<void> {
  await relaunch();
}
