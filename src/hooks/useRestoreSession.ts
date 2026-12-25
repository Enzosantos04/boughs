import { useMutation, useQueryClient } from "@tanstack/react-query";
import { restoreSession } from "../api/sessions";
import { useActiveSession } from "../context/ActiveSessionContext";
import { sessionsKey } from "./useSessions";

/** Puts a removed session back in the list and opens it, as it was before. */
export function useRestoreSession() {
  const queryClient = useQueryClient();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: restoreSession,
    onSuccess: async (_, id) => {
      await queryClient.invalidateQueries({ queryKey: sessionsKey });
      setActiveSessionId(id);
    },
  });
}
