import { Channel, invoke } from "@tauri-apps/api/core";

/** The version of the update, or `null` if this is the latest one. */
export function findUpdate() {
  return invoke<string | null>("find_update");
}

/** Closes the app and opens the new version. `onProgress` gets a percentage. */
export function installUpdate(onProgress: (percent: number) => void) {
  const progress = new Channel<number>();
  progress.onmessage = onProgress;
  return invoke<void>("install_update", { progress });
}
