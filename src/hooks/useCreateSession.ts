import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { AgentKind } from "../api/agents";
import { createSession } from "../api/sessions";
import { openTerminal } from "./openTerminal";

interface NewSession {
  agent: AgentKind;
  prompt: string;
  repoPath: string;
  separateCopy: boolean;
}

export function useCreateSession() {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: (input: NewSession) =>
      openTerminal(queryClient, (connection) => createSession({ ...input, ...connection })),
  });
}
