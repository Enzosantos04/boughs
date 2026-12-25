import { open } from "@tauri-apps/plugin-dialog";

/** Returns `null` if the user cancels. */
export function pickFolder() {
  return open({ directory: true, title: "Escolha a pasta do projeto" });
}
