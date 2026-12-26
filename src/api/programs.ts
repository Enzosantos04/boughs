import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";

export interface Program {
  /** With `~` for the user's folder. `null` if it cannot be used. */
  path: string | null;
  /** `null` if it was not found, or if it does not matter. */
  version: string | null;
  /** Why it cannot be used. `null` if it can. */
  error: unknown;
}

export interface Programs {
  claude: Program;
  git: Program;
}

/** Whether what Boughs needs is installed. */
export function checkPrograms() {
  return invoke<Programs>("check_programs");
}

/** Installs Claude Code, or updates it if it is too old. Takes minutes. */
export function installClaude() {
  return invoke<void>("install_claude");
}

/** Whether Claude Code has an account to use. */
export function isSignedIn() {
  return invoke<boolean>("is_signed_in");
}

/** Opens the browser and does not wait for the user to finish. */
export function signIn() {
  return invoke<void>("sign_in");
}

export function getAppVersion() {
  return getVersion();
}
