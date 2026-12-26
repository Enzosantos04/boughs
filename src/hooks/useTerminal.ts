import { useEffect, useRef } from "react";
import { refreshTerminal, type TerminalInstance } from "../components/Terminal/terminals";

/** Waits for the window drag to settle: every resize makes Claude redraw the screen. */
const RESIZE_DELAY_MS = 100;

/** Shows the terminal in the `ref` element and follows its size. */
export function useTerminal(terminal: TerminalInstance) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const container = ref.current;
    if (!container) return;

    const { xterm, fit, host } = terminal;
    container.append(host);
    if (!xterm.element) xterm.open(host);
    refreshTerminal(terminal);
    xterm.focus();

    let timer: number | undefined;
    const observer = new ResizeObserver(() => {
      clearTimeout(timer);
      timer = window.setTimeout(() => fit.fit(), RESIZE_DELAY_MS);
    });
    observer.observe(container);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
      host.remove();
    };
  }, [terminal]);

  return ref;
}
