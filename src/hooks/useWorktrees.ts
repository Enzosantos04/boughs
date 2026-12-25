import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  deleteWorktree,
  getWorktreeFolder,
  listWorktrees,
  openWorktreeFolder,
} from "../api/worktrees";

const worktreesKey = ["worktrees"] as const;

/** Read again each time the settings open: the agents change them all the time. */
export function useWorktrees() {
  return useQuery({ queryKey: worktreesKey, queryFn: listWorktrees, staleTime: 0 });
}

export function useWorktreeFolder() {
  return useQuery({ queryKey: ["worktree-folder"], queryFn: getWorktreeFolder });
}

export function useOpenWorktreeFolder() {
  return useMutation({ mutationFn: openWorktreeFolder });
}

/** Stops at the first one that cannot be deleted. */
export function useDeleteWorktrees() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (sessionIds: string[]) => {
      for (const id of sessionIds) await deleteWorktree(id);
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: worktreesKey }),
  });
}
