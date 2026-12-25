import { useMutation, useQueryClient } from "@tanstack/react-query";
import { removeSession, type Session } from "../api/sessions";
import { disposeTerminal } from "../components/Terminal/terminals";
import { useActiveSession } from "../context/ActiveSessionContext";
import { sessionsKey } from "./useSessions";

export function useRemoveSession() {
  const queryClient = useQueryClient();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: ({ id }: Session) => removeSession(id),
    onSuccess: async (_, { id }) => {
      setActiveSessionId(null);
      disposeTerminal(id);
      await queryClient.invalidateQueries({ queryKey: sessionsKey });
    },
  });
}
