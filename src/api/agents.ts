import { invoke } from "@tauri-apps/api/core";

export type AgentKind = "claude" | "codex" | "openCode";

export interface Agent {
  kind: AgentKind;
  name: string;
  supported: boolean;
}

export function listAgents() {
  return invoke<Agent[]>("list_agents");
}
