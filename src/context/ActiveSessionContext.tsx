import { createContext, use, useMemo, useState, type ReactNode } from "react";

export interface OpenSession {
  id: string;
  /** Shows its diff instead of the terminal. */
  reviewing: boolean;
}

interface ActiveSession {
  openSession: OpenSession | null;
  /** Opens the session in its terminal. */
  setActiveSessionId: (id: string | null) => void;
  openDiff: (id: string) => void;
}

const ActiveSessionContext = createContext<ActiveSession | null>(null);

export function ActiveSessionProvider({ children }: { children: ReactNode }) {
  const [open, setOpen] = useState<OpenSession | null>(null);
  const value = useMemo(
    () => ({
      openSession: open,
      setActiveSessionId: (id: string | null) =>
        setOpen(id === null ? null : { id, reviewing: false }),
      openDiff: (id: string) => setOpen({ id, reviewing: true }),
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
