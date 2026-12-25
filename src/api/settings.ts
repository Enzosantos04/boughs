import { invoke } from "@tauri-apps/api/core";

export type Language = "english" | "portuguese";
export type TimelineRange = "twoHours" | "eightHours" | "oneDay";

export interface Settings {
  language: Language;
  notifyNeedsYou: boolean;
  notifyFinished: boolean;
  /** When the usage of a plan goes over 80%. */
  notifyUsage: boolean;
  timelineRange: TimelineRange;
  /** Whether the footer shows the usage. */
  showUsage: boolean;
}

export function getSettings() {
  return invoke<Settings>("get_settings");
}

export function saveSettings(settings: Settings) {
  return invoke<void>("save_settings", { settings });
}
