import { open } from "@tauri-apps/plugin-dialog";

/** Devolve `null` se o usuário cancelar. */
export function pickFolder() {
  return open({ directory: true, title: "Escolha a pasta do projeto" });
}
