import { useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { attachSession } from "../api/sessions";
import { openTerminal } from "./openTerminal";
import { useSessions } from "./useSessions";

/** The list may come again before Rust takes the first call. */
const attaching = new Set<string>();

/** Creates the terminals of the sessions that others started. Used once, by the app. */
export function useAttachTerminals() {
  const queryClient = useQueryClient();
  const { data: sessions } = useSessions();

  useEffect(() => {
    for (const { id, awaitingTerminal } of sessions ?? []) {
      if (!awaitingTerminal || attaching.has(id)) continue;
      attaching.add(id);
      openTerminal(queryClient, async (connection) => {
        await attachSession({ id, ...connection });
        return id;
      })
        .catch((error: unknown) => console.error("could not show the session:", error))
        .finally(() => attaching.delete(id));
    }
  }, [queryClient, sessions]);
}
