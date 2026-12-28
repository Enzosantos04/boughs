import { createContext, use, useMemo, useState, type ReactNode } from "react";

/** A file or folder that is open next to the terminal. */
export interface OpenPath {
  path: string;
  /** Where to go in the file. */
  line: number | null;
}

export interface OpenSession {
  id: string;
  /** Shows its diff instead of the terminal. */
  reviewing: boolean;
  /** Stays while the diff is shown, for when the terminal is back. */
  openPath: OpenPath | null;
}

interface ActiveSession {
  openSession: OpenSession | null;
  /** Opens the session in its terminal. */
  setActiveSessionId: (id: string | null) => void;
  openDiff: (id: string) => void;
  /** Opens it next to the terminal of the open session. `null` closes it. */
  setOpenPath: (openPath: OpenPath | null) => void;
}

const ActiveSessionContext = createContext<ActiveSession | null>(null);

export function ActiveSessionProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState<OpenSession | null>(null);
  const value = useMemo(
    () => ({
      openSession: open,
      setActiveSessionId: (id: string | null) =>
        setOpen((last) => (id === null ? null : openAt(last, id, false))),
      openDiff: (id: string) => setOpen((last) => openAt(last, id, true)),
      setOpenPath: (openPath: OpenPath | null) => setOpen((last) => last && { ...last, openPath }),
    }),
    [open],
  );
  return <ActiveSessionContext value={value}>{children}</ActiveSessionContext>;
}

/** What was open next to the terminal belongs to its session. */
function openAt(last: OpenSession | null, id: string, reviewing: boolean): OpenSession {
  return { id, reviewing, openPath: last?.id === id ? last.openPath : null };
}

export function useActiveSession() {
  const value = use(ActiveSessionContext);
  if (!value) throw new Error("useActiveSession must be used within ActiveSessionProvider");
  return value;
}
