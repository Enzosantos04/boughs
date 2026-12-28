import { useQueryClient } from "@tanstack/react-query";
import { getProject } from "../api/projects";
import { useActiveSession } from "../context/ActiveSessionContext";
import { useProjectSelection } from "../context/ProjectContext";
import { projectKey } from "./useProject";
import { projectsKey } from "./useProjects";

/**
 * Opening a session may start git in its folder, and git writes the path in
 * another way. Then the view has to go to the new one, with that session open.
 */
export function useFollowProject() {
  const queryClient = useQueryClient();
  const { selectedPath, selectProject } = useProjectSelection();
  const { setActiveSessionId } = useActiveSession();

  return async (sessionId: string) => {
    if (selectedPath === null) return;
    // The session is open even if this fails.
    const project = await getProject(selectedPath).catch(() => null);
    if (!project) return;
    queryClient.setQueryData(projectKey(project.path), project);
    void queryClient.invalidateQueries({ queryKey: projectsKey });
    if (project.path === selectedPath) return;
    setActiveSessionId(sessionId);
    selectProject(project.path);
  };
}
