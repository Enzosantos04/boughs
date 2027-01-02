import { keepPreviousData, useQuery } from "@tanstack/react-query";
import type { AgentKind } from "../api/agents";
import { getSessionTotals, getTokenReport } from "../api/tokens";

/** Nothing tells when they change, because the agents also run outside the app. */
const INTERVAL_MS = 60_000;

/** Shows the last one while another is being read. */
export function useTokenReport(agent: AgentKind | null, days: number) {
  return useQuery({
    queryKey: ["tokens", agent, days],
    queryFn: () => getTokenReport(agent, days),
    placeholderData: keepPreviousData,
    staleTime: 0,
    refetchInterval: INTERVAL_MS,
  });
}

export function useSessionTotals() {
  return useQuery({
    queryKey: ["session-totals"],
    queryFn: getSessionTotals,
    staleTime: 0,
    refetchInterval: INTERVAL_MS,
  });
}
