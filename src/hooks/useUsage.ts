import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";
import { getClaudeUsage, getCodexUsage, onUsageChanged, type Usage } from "../api/usage";

const CLAUDE_KEY = ["usage", "claude"] as const;
const CODEX_KEY = ["usage", "codex"] as const;
/** Codex goes to its server, so it is not asked at every focus. */
const CODEX_STALE_MS = 60_000;
const CODEX_INTERVAL_MS = 5 * 60_000;

function useClaudeUsage() {
  return useQuery({ queryKey: CLAUDE_KEY, queryFn: getClaudeUsage });
}

/** Nothing tells when it changes, because Codex runs outside the app. */
function useCodexUsage() {
  return useQuery({
    queryKey: CODEX_KEY,
    queryFn: getCodexUsage,
    staleTime: CODEX_STALE_MS,
    refetchInterval: CODEX_INTERVAL_MS,
    refetchOnWindowFocus: true,
  });
}

/** The limits of each account. Empty if there is nothing to say about it. */
export function useUsage(now: number) {
  const claude = useClaudeUsage();
  const codex = useCodexUsage();
  // A limit that has reset says nothing until the next response.
  const current = (usage: Usage[] = []) =>
    usage.filter(({ resetsAt }) => Date.parse(resetsAt) > now);
  return {
    claude: current(claude.data),
    isClaudePending: claude.isPending,
    // Signed out since the last answer, for example.
    codex: codex.isError ? [] : current(codex.data),
  };
}

/** Reads the usage of Claude again whenever Rust says that it changed. Used once, by the app. */
export function useUsageUpdates() {
  const queryClient = useQueryClient();
  useEffect(() => {
    const refresh = () => void queryClient.invalidateQueries({ queryKey: CLAUDE_KEY });
    const stop = onUsageChanged(refresh);
    // For what may have changed before Rust was being listened to.
    void stop.then(refresh);
    return () => void stop.then((unlisten) => unlisten());
  }, [queryClient]);
}
