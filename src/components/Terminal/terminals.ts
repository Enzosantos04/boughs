import { FitAddon } from "@xterm/addon-fit";
import { Terminal as Xterm } from "@xterm/xterm";
import { resizeSession, writeSession } from "../../api/sessions";

/**
 * Os terminais vivem fora do React: continuam recebendo saída e mantêm o
 * histórico mesmo quando não estão na tela.
 */
export interface TerminalInstance {
  xterm: Xterm;
  fit: FitAddon;
  /** Elemento onde o xterm foi aberto. Muda de lugar na página junto com ele. */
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
    fontSize: 13,
    lineHeight: 1.2,
    theme: {
      background: color("--color-bg"),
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
  // O xterm envia o mesmo código para Enter e Shift+Enter; o Claude entende Esc+Enter como nova linha.
  xterm.attachCustomKeyEventHandler((event) => {
    if (event.key !== "Enter" || !event.shiftKey || event.isComposing) return true;
    event.preventDefault();
    if (event.type === "keydown") send("\x1b\r");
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

/** Uma chamada por vez, para as teclas chegarem na ordem em que foram digitadas. */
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

/** Digitar ou redimensionar depois que o processo terminou não é um erro para o usuário. */
function ignoreClosedSession(error: unknown) {
  console.debug("sessão encerrada:", error);
}
