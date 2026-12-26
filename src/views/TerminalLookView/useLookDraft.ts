import { useEffect, useEffectEvent, useRef, useState } from "react";
import type { TerminalLook } from "../../api/settings";
import { useSaveSettings, useSettings } from "../../hooks/useSettings";

const SAVE_DELAY_MS = 300;

/** The look as the user changes it. It saves only when they stop, not at every step of a drag. */
export function useLookDraft() {
  const settings = useSettings();
  const { mutate, error } = useSaveSettings();
  // Stays until it is saved, or undone if it cannot be.
  const [draft, setDraft] = useState<TerminalLook | null>(null);
  const unsaved = useRef<TerminalLook | null>(null);
  const look = draft ?? settings.terminal;

  function change(changes: Partial<TerminalLook>) {
    unsaved.current = { ...(unsaved.current ?? look), ...changes };
    setDraft(unsaved.current);
  }

  const save = useEffectEvent(() => {
    const terminal = unsaved.current;
    if (!terminal) return;
    unsaved.current = null;
    mutate(
      { ...settings, terminal },
      { onSettled: () => setDraft((current) => (current === terminal ? null : current)) },
    );
  });

  useEffect(() => {
    if (!draft) return;
    const timer = setTimeout(() => save(), SAVE_DELAY_MS);
    return () => clearTimeout(timer);
  }, [draft]);
  // Leaving the screen does not lose the last change.
  useEffect(() => () => save(), []);

  return { look, change, error };
}
