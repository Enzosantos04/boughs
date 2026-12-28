import { useMutation, useQueryClient } from "@tanstack/react-query";
import { restoreProject } from "../api/projects";
import { projectsKey } from "./useProjects";

/** Puts a removed project back where it was. */
export function useRestoreProject() {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: restoreProject,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: projectsKey }),
  });
}
