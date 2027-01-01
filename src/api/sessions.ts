import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { Agent, AgentKind } from "./agents";

export type SessionStatus =
  /** No word from the agent yet. */
  | "Starting"
  | "Working"
  | "NeedsYou"
  /** The turn is over, and the agent takes another prompt. */
  | "Done"
  /** The turn ended with an API error. */
  | "Failed"
  /** The process is gone. */
  | "Stopped";

export interface StatusChange {
  status: SessionStatus;
  /** ISO 8601, in UTC. */
  at: string;
}

export interface Activity {
  /** Name of the tool in Claude Code, such as `Bash`. */
  tool: string;
  detail: string | null;
}

export interface Worktree {
  path: string;
  branch: string;
  baseBranch: string;
}

/** An agent that Claude Code runs inside a session. */
export interface Subagent {
  id: string;
  /** The subagent that started it. `null` if it was the session. */
  parentId: string | null;
  name: string;
  status: SessionStatus;
  /** Oldest first. The first one is when it started. */
  changes: StatusChange[];
  activity: Activity | null;
}

export interface Session {
  id: string;
  agent: Agent;
  /** First message to the agent. `null` if the session started without one. */
  prompt: string | null;
  repoPath: string;
  /** `null` if it works right in the folder of the project. */
  worktree: Worktree | null;
  status: SessionStatus;
  /** ISO 8601, in UTC. */
  createdAt: string;
  /** ISO 8601, in UTC. `null` while the session is open. */
  endedAt: string | null;
  /** ISO 8601, in UTC. `null` if it was not merged, or if it was resumed after that. */
  mergedAt: string | null;
  /** Oldest first. */
  changes: StatusChange[];
  /** What it waits for or, if it is working, the last tool it used. */
  activity: Activity | null;
  /** Error code of the last turn, if it failed. */
  failure: string | null;
  /** The session that started this one. `null` if it was the user. */
  parentId: string | null;
  /** Oldest first. Empty when the session is not open. */
  subagents: Subagent[];
  /** Another session started it, and `attachSession` was not called yet. */
  awaitingTerminal: boolean;
  /** Its order in the project, from 0. It never changes. */
  place: number;
}

export interface SessionExit {
  code: number | null;
}

export interface TerminalSize {
  cols: number;
  rows: number;
}

/** What links a terminal to the process of its session. */
export interface TerminalConnection {
  size: TerminalSize;
  onOutput: (bytes: Uint8Array) => void;
  onExit: (exit: SessionExit) => void;
}

interface CreateSessionInput extends TerminalConnection {
  agent: AgentKind;
  prompt: string;
  repoPath: string;
  /** Without it, the session works right in the folder. */
  separateCopy: boolean;
}

interface OpenSessionInput extends TerminalConnection {
  id: string;
}

/** Returns the ID of the session. */
export function createSession({ onOutput, onExit, ...input }: CreateSessionInput) {
  return invoke<string>("create_session", { ...input, ...channels({ onOutput, onExit }) });
}

/** Opens a session that has ended, with its conversation. */
export function resumeSession({ onOutput, onExit, ...input }: OpenSessionInput) {
  return invoke<void>("resume_session", { ...input, ...channels({ onOutput, onExit }) });
}

/** Shows a session that another one started. Its output comes since the beginning. */
export function attachSession({ onOutput, onExit, ...input }: OpenSessionInput) {
  return invoke<void>("attach_session", { ...input, ...channels({ onOutput, onExit }) });
}

function channels({ onOutput, onExit }: Omit<TerminalConnection, "size">) {
  const output = new Channel<ArrayBuffer>((buffer) => onOutput(new Uint8Array(buffer)));
  const exit = new Channel<SessionExit>(onExit);
  return { output, exit };
}

export function listSessions() {
  return invoke<Session[]>("list_sessions");
}

/** Returns a promise for the function that stops listening. */
export function onSessionsChanged(callback: () => void) {
  return listen("sessions-changed", callback);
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

/** Undoes `removeSession`. */
export function restoreSession(id: string) {
  return invoke<void>("restore_session", { id });
}
