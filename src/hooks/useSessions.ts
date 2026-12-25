import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { listSessions, onSessionsChanged } from "../api/sessions";

export const sessionsKey = ["sessions"] as const;

export function useSessions() {
  return useQuery({ queryKey: sessionsKey, queryFn: listSessions });
}

/** Reads the sessions again whenever Rust says that something changed. Used once, by the app. */
export function useSessionUpdates() {
  const queryClient = useQueryClient();
  useEffect(() => {
    const refresh = () => void queryClient.invalidateQueries({ queryKey: sessionsKey });
    const stop = onSessionsChanged(refresh);
    // For what may have changed before Rust was being listened to.
    void stop.then(refresh);
    return () => void stop.then((unlisten) => unlisten());
  }, [queryClient]);
}
