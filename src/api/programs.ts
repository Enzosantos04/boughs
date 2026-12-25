import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";

export interface Program {
  /** `null` if it was not found, or if it does not matter. */
  version: string | null;
  /** Why it cannot be used. `null` if it can. */
  error: string | null;
}

export interface Programs {
  claude: Program;
  git: Program;
}

/** Whether what Boughs needs is installed. */
export function checkPrograms() {
  return invoke<Programs>("check_programs");
}

export function getAppVersion() {
  return getVersion();
}
