import { Channel, invoke } from "@tauri-apps/api/core";

import type { Agent, AgentKind } from "./agents";

export type SessionStatus = "Starting" | "Stopped";

export interface Session {
  id: string;
  agent: Agent;
  cwd: string;
  status: SessionStatus;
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
  cwd: string;
  size: TerminalSize;
  onOutput: (bytes: Uint8Array) => void;
  onExit: (exit: SessionExit) => void;
}

export function createSession({ agent, cwd, size, onOutput, onExit }: CreateSessionInput) {
  const output = new Channel<ArrayBuffer>((buffer) => onOutput(new Uint8Array(buffer)));
  const exit = new Channel<SessionExit>(onExit);
  return invoke<Session>("create_session", { agent, cwd, size, output, exit });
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
