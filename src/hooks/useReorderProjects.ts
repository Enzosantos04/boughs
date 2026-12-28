import { useMutation, useQueryClient } from "@tanstack/react-query";
import { reorderProjects, type RecentProject } from "../api/projects";
import { projectsKey } from "./useProjects";

const reorderKey = ["reorder-projects"] as const;

/** Shows the new order before it is saved. */
export function useReorderProjects() {
  const queryClient = useQueryClient();
  // With another change on its way, the list from Rust would be out of date.
  const isLast = () => queryClient.isMutating({ mutationKey: reorderKey }) === 1;

  return useMutation({
    mutationKey: reorderKey,
    // One at a time, so that the last order is the one that stays.
    scope: { id: "reorder-projects" },
    mutationFn: (projects: RecentProject[]) => reorderProjects(projects.map(({ path }) => path)),
    onMutate: async (projects) => {
      await queryClient.cancelQueries({ queryKey: projectsKey });
      const before = queryClient.getQueryData<RecentProject[]>(projectsKey);
      queryClient.setQueryData(projectsKey, projects);
      return before;
    },
    onError: (_error, _projects, before) => {
      if (isLast()) queryClient.setQueryData(projectsKey, before);
    },
    onSettled: () => {
      if (isLast()) void queryClient.invalidateQueries({ queryKey: projectsKey });
    },
  });
}
