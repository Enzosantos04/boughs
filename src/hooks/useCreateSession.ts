import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { AgentKind } from "../api/agents";
import { createSession } from "../api/sessions";
import { openTerminal } from "./openTerminal";
import { useFollowProject } from "./useFollowProject";

interface NewSession {
  agent: AgentKind;
  prompt: string;
  repoPath: string;
  separateCopy: boolean;
}

export function useCreateSession() {
  const queryClient = useQueryClient();
  const followProject = useFollowProject();

  return useMutation({
    mutationFn: async (input: NewSession) => {
      const id = await openTerminal(queryClient, (connection) =>
        createSession({ ...input, ...connection }),
      );
      await followProject(id);
      return id;
    },
  });
}
