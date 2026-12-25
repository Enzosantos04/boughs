import { createContext, use, useMemo, useState, type ReactNode } from "react";

interface ActiveSession {
  activeSessionId: string | null;
  setActiveSessionId: (id: string | null) => void;
}

const ActiveSessionContext = createContext<ActiveSession | null>(null);

export function ActiveSessionProvider({ children }: { children: ReactNode }) {
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const value = useMemo(() => ({ activeSessionId, setActiveSessionId }), [activeSessionId]);
  return <ActiveSessionContext value={value}>{children}</ActiveSessionContext>;
}

export function useActiveSession() {
  const value = use(ActiveSessionContext);
  if (!value) throw new Error("useActiveSession must be used within ActiveSessionProvider");
  return value;
}
