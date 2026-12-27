import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { AgentKind } from "../api/agents";
import { getProject } from "../api/projects";
import { createSession } from "../api/sessions";
import { useActiveSession } from "../context/ActiveSessionContext";
import { useProjectSelection } from "../context/ProjectContext";
import { openTerminal } from "./openTerminal";
import { projectKey } from "./useProject";
import { projectsKey } from "./useProjects";

interface NewSession {
  agent: AgentKind;
  prompt: string;
  repoPath: string;
  separateCopy: boolean;
}

export function useCreateSession() {
  const queryClient = useQueryClient();
  const { selectProject } = useProjectSelection();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: async (input: NewSession) => {
      const id = await openTerminal(queryClient, (connection) =>
        createSession({ ...input, ...connection }),
      );
      // The session may have started git in the folder. It is open either way.
      const project = await getProject(input.repoPath).catch(() => null);
      if (project) {
        queryClient.setQueryData(projectKey(project.path), project);
        void queryClient.invalidateQueries({ queryKey: projectsKey });
        if (project.path !== input.repoPath) {
          // Git writes the path in another way. This takes the dialog away, so
          // it cannot open the session itself.
          setActiveSessionId(id);
          selectProject(project.path);
        }
      }
      return id;
    },
  });
}
