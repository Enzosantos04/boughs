import { useMutation, useQueryClient } from "@tanstack/react-query";
import { pickFolder } from "../api/dialog";
import { openProject } from "../api/projects";
import { useActiveSession } from "../context/ActiveSessionContext";
import { useProjectSelection } from "../context/ProjectContext";
import { projectKey } from "./useProject";
import { projectsKey } from "./useProjects";

/** Opens the given folder, or asks for one. Fails if it is a repository that sessions cannot use. */
export function useOpenProject() {
  const queryClient = useQueryClient();
  const { selectProject } = useProjectSelection();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: async (folder?: string) => {
      const chosen = folder ?? (await pickFolder());
      return chosen ? openProject(chosen) : null;
    },
    onSuccess: (project) => {
      if (!project) return;
      queryClient.setQueryData(projectKey(project.path), project);
      void queryClient.invalidateQueries({ queryKey: projectsKey });
      setActiveSessionId(null);
      selectProject(project.path);
    },
  });
}
