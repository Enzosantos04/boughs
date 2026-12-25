import { Channel, invoke } from "@tauri-apps/api/core";

import type { Agent, AgentKind } from "./agents";

export type SessionStatus = "Starting" | "Stopped";

export interface Worktree {
  path: string;
  branch: string;
  baseBranch: string;
}

export interface Session {
  id: string;
  agent: Agent;
  repoPath: string;
  /** `null` in sessions created before worktrees existed. */
  worktree: Worktree | null;
  status: SessionStatus;
  /** ISO 8601, in UTC. */
  createdAt: string;
}

export interface SessionExit {
  code: number | null;
}

export interface TerminalSize {
  cols: number;
  rows: number;
}

interface CreateSessionInput {
  agent: AgentKind;
  repoPath: string;
  size: TerminalSize;
  onOutput: (bytes: Uint8Array) => void;
  onExit: (exit: SessionExit) => void;
}

export function createSession({ agent, repoPath, size, onOutput, onExit }: CreateSessionInput) {
  const output = new Channel<ArrayBuffer>((buffer) => onOutput(new Uint8Array(buffer)));
  const exit = new Channel<SessionExit>(onExit);
  return invoke<Session>("create_session", { agent, repoPath, size, output, exit });
}

export function listSessions() {
  return invoke<Session[]>("list_sessions");
}

export function writeSession(id: string, data: string) {
  return invoke<void>("write_session", { id, data });
}

export function resizeSession(id: string, size: TerminalSize) {
  return invoke<void>("resize_session", { id, size });
}

export function stopSession(id: string) {
  return invoke<void>("stop_session", { id });
}

export function removeSession(id: string) {
  return invoke<void>("remove_session", { id });
}
