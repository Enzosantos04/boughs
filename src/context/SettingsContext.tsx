import { createContext, use, useMemo, useState, type ReactNode } from "react";

interface SettingsScreen {
  isOpen: boolean;
  openSettings: () => void;
  closeSettings: () => void;
}

const SettingsContext = createContext<SettingsScreen | null>(null);

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [isOpen, setOpen] = useState(false);
  const value = useMemo(
    () => ({
      isOpen,
      openSettings: () => setOpen(true),
      closeSettings: () => setOpen(false),
    }),
    [isOpen],
  );
  return <SettingsContext value={value}>{children}</SettingsContext>;
}

export function useSettingsScreen() {
  const value = use(SettingsContext);
  if (!value) throw new Error("useSettingsScreen must be used within SettingsProvider");
  return value;
}
