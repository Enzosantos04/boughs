import { createContext, use, useMemo, useState, type ReactNode } from "react";

interface OpenSession {
  id: string;
  /** What to show instead of the terminal. */
  diff: OpenDiff | null;
}

interface OpenDiff {
  /** File to start from. `null` for the first one. */
  path: string | null;
}

interface ActiveSession {
  activeSessionId: string | null;
  activeDiff: OpenDiff | null;
  /** Opens the session in its terminal. */
  setActiveSessionId: (id: string | null) => void;
  openDiff: (id: string, path?: string) => void;
}

const ActiveSessionContext = createContext<ActiveSession | null>(null);

export function ActiveSessionProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState<OpenSession | null>(null);
  const value = useMemo(
    () => ({
      activeSessionId: open?.id ?? null,
      activeDiff: open?.diff ?? null,
      setActiveSessionId: (id: string | null) => setOpen(id === null ? null : { id, diff: null }),
      openDiff: (id: string, path?: string) => setOpen({ id, diff: { path: path ?? null } }),
    }),
    [open],
  );
  return <ActiveSessionContext value={value}>{children}</ActiveSessionContext>;
}

export function useActiveSession() {
  const value = use(ActiveSessionContext);
  if (!value) throw new Error("useActiveSession must be used within ActiveSessionProvider");
  return value;
}
