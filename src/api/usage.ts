import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** How much was used of one of the limits of an account. */
export interface Usage {
  /** Length of the limit, such as 300 for the 5-hour one. */
  minutes: number;
  /** From 0 to 100. */
  usedPercent: number;
  /** ISO 8601, in UTC. */
  resetsAt: string;
  /** ISO 8601, in UTC. */
  updatedAt: string;
}

/** As of the last response of any session. Empty without a subscription. */
export function getClaudeUsage() {
  return invoke<Usage[]>("get_claude_usage");
}

/** Asks Codex. Empty if it is not installed, and fails if the user is signed out. */
export function getCodexUsage() {
  return invoke<Usage[]>("get_codex_usage");
}

/** Returns a promise for the function that stops listening. */
export function onUsageChanged(callback: () => void) {
  return listen("usage-changed", callback);
}
