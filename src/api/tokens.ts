import { invoke } from "@tauri-apps/api/core";
import type { AgentKind } from "./agents";

export interface Amount {
  tokens: number;
  /** In dollars, at the prices of the API. Leaves out models without a known price. */
  cost: number;
}

/** Each token is in only one of them. */
export type TokenPart = "input" | "cacheWrite" | "cacheRead" | "output";

/** What the agents used in some days. The lists start with the largest cost. */
export interface TokenReport {
  total: Amount;
  mix: Record<TokenPart, Amount>;
  /** Such as 2027-01-31, oldest first. Without the days when nothing was used. */
  days: (Amount & { day: string })[];
  agents: (Amount & { agent: AgentKind; conversations: number })[];
  models: (Amount & { agent: AgentKind; model: string; hasPrice: boolean })[];
  projects: (Amount & { path: string })[];
  /** The ones that ever used any, whatever the report is about. */
  knownAgents: AgentKind[];
}

/** What the sessions of Boughs did since the first one. */
export interface SessionTotals {
  sessions: number;
  workedSeconds: number;
  merged: number;
  /** ISO 8601, in UTC. `null` if there were no sessions. */
  since: string | null;
}

/**
 * For the last days, today included. `null` for all the agents. The first time
 * takes a few seconds, to read every conversation on the computer.
 */
export function getTokenReport(agent: AgentKind | null, days: number) {
  return invoke<TokenReport>("get_token_report", { agent, days });
}

export function getSessionTotals() {
  return invoke<SessionTotals>("get_session_totals");
}
