import { useMutation, useQueryClient } from "@tanstack/react-query";
import { removeProject, type RecentProject } from "../api/projects";
import { projectsKey } from "./useProjects";

/** Without `endSessions`, fails with `ProjectInUse` if there are open sessions. */
export function useRemoveProject() {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: ({ project, endSessions }: { project: RecentProject; endSessions: boolean }) =>
      removeProject(project.path, endSessions),
    onSuccess: async (_, { project }) => {
      await queryClient.cancelQueries({ queryKey: projectsKey });
      queryClient.setQueryData<RecentProject[]>(projectsKey, (projects) =>
        projects?.filter(({ path }) => path !== project.path),
      );
    },
    onSettled: () => void queryClient.invalidateQueries({ queryKey: projectsKey }),
  });
}
