import { FitAddon } from "@xterm/addon-fit";
import { Terminal as Xterm } from "@xterm/xterm";
import { resizeSession, writeSession } from "../../api/sessions";

/**
 * Terminals live outside React: they keep receiving output and keep their
 * scrollback even when they are not on screen.
 */
export interface TerminalInstance {
  xterm: Xterm;
  fit: FitAddon;
  /** Element xterm was opened in. It moves around the page together with xterm. */
  host: HTMLDivElement;
}

const terminals = new Map<string, TerminalInstance>();

export function createTerminal(): TerminalInstance {
  const styles = getComputedStyle(document.documentElement);
  const color = (name: string) => styles.getPropertyValue(name).trim();

  const xterm = new Xterm({
    cols: 100,
    rows: 30,
    scrollback: 10_000,
    fontFamily: color("--font-mono"),
    fontSize: 12,
    lineHeight: 1.2,
    theme: {
      background: color("--color-terminal"),
      foreground: color("--color-text"),
      cursor: color("--color-accent"),
      selectionBackground: color("--color-selection"),
    },
  });
  const fit = new FitAddon();
  xterm.loadAddon(fit);

  const host = document.createElement("div");
  host.style.height = "100%";
  return { xterm, fit, host };
}

export function registerTerminal(sessionId: string, terminal: TerminalInstance) {
  const { xterm } = terminal;
  const send = createWriter(sessionId);

  xterm.onData(send);
  xterm.onResize(({ cols, rows }) => {
    resizeSession(sessionId, { cols, rows }).catch(ignoreClosedSession);
  });
  // xterm sends the same code for Enter and Shift+Enter; Claude reads Esc+Enter as a new line.
  xterm.attachCustomKeyEventHandler((event) => {
    if (event.key !== "Enter" || !event.shiftKey || event.isComposing) return true;
    event.preventDefault();
    if (event.type === "keydown") void send("\x1b\r");
    return false;
  });

  terminals.set(sessionId, terminal);
}

export function getTerminal(sessionId: string) {
  return terminals.get(sessionId);
}

export function disposeTerminal(sessionId: string) {
  terminals.get(sessionId)?.xterm.dispose();
  terminals.delete(sessionId);
}

/** One call at a time, so keys arrive in the order they were typed. */
function createWriter(sessionId: string) {
  let pending = "";
  let sending = false;

  return async (data: string) => {
    pending += data;
    if (sending) return;
    sending = true;
    while (pending) {
      const chunk = pending;
      pending = "";
      await writeSession(sessionId, chunk).catch(ignoreClosedSession);
    }
    sending = false;
  };
}

/** Typing or resizing after the process has exited is not an error for the user. */
function ignoreClosedSession(error: unknown) {
  console.debug("session closed:", error);
}
