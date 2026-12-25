import { useMutation, useQueryClient } from "@tanstack/react-query";
import { resumeSession } from "../api/sessions";
import { useActiveSession } from "../context/ActiveSessionContext";
import { openTerminal } from "./openTerminal";

/** Opens a session that has ended, with its conversation, and shows its terminal. */
export function useResumeSession() {
  const queryClient = useQueryClient();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: (id: string) =>
      openTerminal(queryClient, async (connection) => {
        await resumeSession({ id, ...connection });
        return id;
      }),
    onSuccess: setActiveSessionId,
  });
}
