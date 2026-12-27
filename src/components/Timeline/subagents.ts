import type { Session } from "../../api/sessions";

/** The ID of a session never has it. */
const SEPARATOR = "/";

/**
 * Adds the subagents of each session, as if they were sessions that it started.
 * They have no terminal nor copy of their own.
 */
export function withSubagents(sessions: Session[]): Session[] {
  return sessions.flatMap((session) => [
    session,
    ...session.subagents.map(({ id, parentId, name, status, changes, activity }) => ({
      ...session,
      id: rowId(session.id, id),
      parentId: parentId === null ? session.id : rowId(session.id, parentId),
      prompt: name,
      worktree: null,
      status,
      createdAt: changes[0].at,
      endedAt: status === "Stopped" ? (changes.at(-1)?.at ?? null) : null,
      mergedAt: null,
      changes,
      activity,
      failure: null,
      subagents: [],
      awaitingTerminal: false,
    })),
  ]);
}

function rowId(sessionId: string, subagentId: string) {
  return sessionId + SEPARATOR + subagentId;
}

export function isSubagent({ id }: Session) {
  return id.includes(SEPARATOR);
}

/** The session itself or, for a subagent, the one it runs in. */
export function sessionIdOf(rowId: string) {
  return rowId.split(SEPARATOR, 1)[0];
}
