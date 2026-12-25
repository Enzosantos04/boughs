import { useEffect, useEffectEvent } from "react";
import { isShortcut } from "../platform";

/** Works with the focus in the terminal too: it listens before xterm does. */
export function useShortcut(key: string, action: () => void) {
  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (!isShortcut(event, key)) return;
    event.preventDefault();
    event.stopPropagation();
    action();
  });

  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    window.addEventListener("keydown", listener, { capture: true });
    return () => window.removeEventListener("keydown", listener, { capture: true });
  }, []);
}
