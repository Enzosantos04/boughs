import { useMutation, useQueryClient } from "@tanstack/react-query";
import { mergeSession } from "../api/diff";
import { useActiveSession } from "../context/ActiveSessionContext";
import { diffKey } from "./useDiff";
import { sessionsKey } from "./useSessions";

export function useMergeSession(id: string) {
  const queryClient = useQueryClient();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: (message: string) => mergeSession(id, message),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: sessionsKey });
      setActiveSessionId(null);
    },
    // The changes may have been committed even if the merge failed.
    onError: () => queryClient.invalidateQueries({ queryKey: diffKey(id) }),
  });
}
