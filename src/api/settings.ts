import { invoke } from "@tauri-apps/api/core";

export type Language = "english" | "portuguese";
export type TimelineRange = "twoHours" | "eightHours" | "oneDay";
/** `allDone` is once, for a session and the ones it started. */
export type FinishedNotices = "never" | "allDone" | "eachSubagent";

export interface Settings {
  language: Language;
  notifyNeedsYou: boolean;
  finishedNotices: FinishedNotices;
  /** When the usage of a plan goes over 80%. */
  notifyUsage: boolean;
  timelineRange: TimelineRange;
  /** Whether the footer shows the usage. */
  showUsage: boolean;
  /** Whether a new session gets its own copy of the project. The last choice of the user. */
  separateCopy: boolean;
  /** Whether a session gets the tools to start others. */
  orchestration: boolean;
  /** From 1 to 4. With 1, the sessions that others started start no more. */
  orchestrationLevels: number;
}

export function getSettings() {
  return invoke<Settings>("get_settings");
}

export function saveSettings(settings: Settings) {
  return invoke<void>("save_settings", { settings });
}
