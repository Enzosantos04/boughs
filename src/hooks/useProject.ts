import { useQuery } from "@tanstack/react-query";
import { getProject } from "../api/projects";

export const projectKey = (path: string) => ["project", path] as const;

/** The branch may change outside the app, so it is read again when the window gets the focus. */
export function useProject(path: string) {
  return useQuery({
    queryKey: projectKey(path),
    queryFn: () => getProject(path),
    refetchOnWindowFocus: "always",
  });
}
