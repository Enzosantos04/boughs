import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openPath, readImage, readPath, revealPath } from "../api/files";

const fileKey = (id: string, path: string) => ["file", id, path] as const;

/** Rust does not say when a file changes. It is read again when the window gets the focus. */
const options = { staleTime: 0, refetchOnWindowFocus: true };

/** What is in a file or folder that the terminal of the session shows. */
export function useFile(id: string, path: string) {
  return useQuery({
    ...options,
    queryKey: fileKey(id, path),
    queryFn: () => readPath(id, path),
  });
}

/** The bytes of an image. */
export function useImage(id: string, path: string) {
  return useQuery({
    ...options,
    queryKey: [...fileKey(id, path), "image"],
    queryFn: () => readImage(id, path),
    // They can be large, and reading them again is fast.
    gcTime: 0,
  });
}

export function useReloadFile(id: string, path: string) {
  const queryClient = useQueryClient();
  return () => void queryClient.invalidateQueries({ queryKey: fileKey(id, path) });
}

/** Opens a path outside of Boughs: in the default app, or in the folder where it is. */
export function useOpenOutside(id: string) {
  return useMutation({
    mutationFn: ({ path, inFolder }: { path: string; inFolder: boolean }) =>
      inFolder ? revealPath(id, path) : openPath(id, path),
  });
}
