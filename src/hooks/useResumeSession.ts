import { useMutation, useQueryClient } from "@tanstack/react-query";
import { resumeSession } from "../api/sessions";
import { useActiveSession } from "../context/ActiveSessionContext";
import { openTerminal } from "./openTerminal";
import { useFollowProject } from "./useFollowProject";

/** Opens a session that has ended, with its conversation, and shows its terminal. */
export function useResumeSession() {
  const queryClient = useQueryClient();
  const followProject = useFollowProject();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: async (id: string) => {
      await openTerminal(queryClient, async (connection) => {
        await resumeSession({ id, ...connection });
        return id;
      });
      await followProject(id);
      return id;
    },
    onSuccess: setActiveSessionId,
  });
}
