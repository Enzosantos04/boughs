import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { getDiff, getFileDiff, type ChangedFile } from "../api/diff";
import type { Session } from "../api/sessions";

const WORKING_INTERVAL_MS = 10_000;

export const diffKey = (id: string) => ["diff", id] as const;

/** Rust does not say when files change, so they are read again when the status does. */
function options({ status, worktree, mergedAt }: Session) {
  return {
    enabled: worktree !== null && mergedAt === null,
    staleTime: 0,
    refetchInterval: status === "Working" ? WORKING_INTERVAL_MS : (false as const),
    refetchOnWindowFocus: status !== "Stopped",
  };
}

/** The files the session changed. */
export function useDiff(session: Session) {
  const { id, changes } = session;
  return useQuery({
    ...options(session),
    queryKey: [...diffKey(id), changes.length],
    queryFn: () => getDiff(id),
    placeholderData: keepPreviousData,
  });
}

/** The changed lines of one of those files. */
export function useFileDiff(session: Session, file: ChangedFile) {
  const { id, changes } = session;
  return useQuery({
    ...options(session),
    queryKey: [...diffKey(id), changes.length, file.path, file.oldPath],
    queryFn: () => getFileDiff(id, file),
    // Only while the same file is read again, not when another one is chosen.
    placeholderData: (previous, query) => (query?.queryKey[3] === file.path ? previous : undefined),
  });
}
