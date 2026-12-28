import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useEffectEvent } from "react";
import { onOpenSession } from "../api/notifications";
import { listSessions } from "../api/sessions";
import { useActiveSession } from "../context/ActiveSessionContext";
import { useProjectSelection } from "../context/ProjectContext";
import { useSettingsScreen } from "../context/SettingsContext";
import { sessionsKey } from "./useSessions";

/** Opens the session of the notification that the user clicked. Used once, by the app. */
export function useOpenFromNotification() {
  const queryClient = useQueryClient();
  const { selectProject } = useProjectSelection();
  const { setActiveSessionId } = useActiveSession();
  const { closeSettings } = useSettingsScreen();

  const open = useEffectEvent(async (id: string) => {
    const sessions = await queryClient.ensureQueryData({
      queryKey: sessionsKey,
      queryFn: listSessions,
    });
    // The user may have taken it off the list.
    const session = sessions.find((session) => session.id === id);
    if (!session) return;
    closeSettings();
    selectProject(session.repoPath);
    setActiveSessionId(id);
  });
  useEffect(() => {
    const stop = onOpenSession((id) => void open(id));
    return () => void stop.then((unlisten) => unlisten());
  }, []);
}
