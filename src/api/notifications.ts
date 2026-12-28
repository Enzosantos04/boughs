import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Tells which session the window shows. `null` if there is none. */
export function setSessionOnScreen(id: string | null) {
  return invoke<void>("set_session_on_screen", { id });
}

/**
 * The user clicked on a notification about a session. Returns a promise for the
 * function that stops listening.
 */
export function onOpenSession(callback: (id: string) => void) {
  return listen<string>("open-session", ({ payload }) => callback(payload));
}
