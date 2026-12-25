import { useQuery } from "@tanstack/react-query";
import { listProjects } from "../api/projects";

export const projectsKey = ["projects"] as const;

/** Their branches may change outside the app, as in `useProject`. */
export function useProjects() {
  return useQuery({
    queryKey: projectsKey,
    queryFn: listProjects,
    refetchOnWindowFocus: "always",
  });
}
