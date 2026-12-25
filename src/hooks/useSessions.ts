import { useQuery } from "@tanstack/react-query";
import { listSessions } from "../api/sessions";

export const sessionsKey = ["sessions"] as const;

export function useSessions() {
  return useQuery({ queryKey: sessionsKey, queryFn: listSessions });
}
