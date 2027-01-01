import { FitAddon } from "@xterm/addon-fit";
import { SerializeAddon } from "@xterm/addon-serialize";
import { Terminal as Xterm, type ITerminalOptions } from "@xterm/xterm";
import { resizeSession, writeSession } from "../../api/sessions";
import { addImages } from "./images/images";
import { isPasteKey, pasteImages } from "./images/paste";

/**
 * Terminals live outside React: they keep receiving output and keep their
 * scrollback even when they are not on screen.
 */
export interface TerminalInstance {
  xterm: Xterm;
  fit: FitAddon;
  /** Element xterm was opened in. It moves around the page together with xterm. */
  host: HTMLDivElement;
  input: TerminalInput;
  /** Shows what the process printed, images included. */
  write: (bytes: Uint8Array) => void;
  /** Call when the process has exited, to bring back the last screen of the conversation. */
  end: () => void;
}

const terminals = new Map<string, TerminalInstance>();

/** The look of all of them. `useTerminalLook` sets it before the first one is created. */
let options: ITerminalOptions = {};

export function setTerminalOptions(next: ITerminalOptions) {
  options = next;
  for (const terminal of terminals.values()) {
    if (terminal.host.isConnected) refreshTerminal(terminal);
  }
}

/**
 * Only for one on screen: the others wait until they are shown, because without a size
 * they cannot fit. xterm ignores what did not change, and so does the process.
 */
export function refreshTerminal({ xterm, fit }: TerminalInstance) {
  xterm.options = options;
  fit.fit();
}

export function createTerminal(): TerminalInstance {
  const xterm = new Xterm({
    cols: 100,
    rows: 30,
    scrollback: 10_000,
    ...options,
  });
  const fit = new FitAddon();
  xterm.loadAddon(fit);

  const input = createInput();
  xterm.onData(input.send);

  const host = document.createElement("div");
  host.style.height = "100%";
  pasteImages(host, input.send);
  const images = addImages(xterm, input.send);
  const end = keepLastScreen(xterm, images.keepAll);
  return { xterm, fit, host, input, write: images.write, end };
}

export function registerTerminal(sessionId: string, terminal: TerminalInstance) {
  const { xterm, input } = terminal;
  input.connect(sessionId);
  xterm.onResize(({ cols, rows }) => {
    resizeSession(sessionId, { cols, rows }).catch(ignoreClosedSession);
  });
  // xterm sends the same code for Enter and Shift+Enter; Claude reads Esc+Enter as a new line.
  xterm.attachCustomKeyEventHandler((event) => {
    if (isPasteKey(event)) return false;
    if (event.key !== "Enter" || !event.shiftKey || event.isComposing) return true;
    event.preventDefault();
    if (event.type === "keydown") input.send("\x1b\r");
    return false;
  });

  // A resumed session already has the terminal of its last run.
  disposeTerminal(sessionId);
  terminals.set(sessionId, terminal);
}

export function getTerminal(sessionId: string) {
  return terminals.get(sessionId);
}

export function disposeTerminal(sessionId: string) {
  terminals.get(sessionId)?.xterm.dispose();
  terminals.delete(sessionId);
}

/** What the serializer writes between the normal screen and the alternate one. */
const ALTERNATE_SCREEN = "\x1b[?1049h\x1b[H";
const LAST_ROW = "\x1b[999;1H";
const HIDE_CURSOR = "\x1b[?25l";

/**
 * Claude Code draws on the alternate screen, which vanishes when it exits. This
 * keeps a copy and puts it back above what was printed after it.
 */
function keepLastScreen(xterm: Xterm, keepImages: () => void) {
  const serializer = new SerializeAddon();
  xterm.loadAddon(serializer);
  let lastScreen: string | null = null;
  let ended = false;

  function restore() {
    if (!ended || lastScreen === null) return;
    const after = serializer.serialize({ excludeAltBuffer: true, excludeModes: true });
    const screen = lastScreen;
    lastScreen = null;
    keepImages();
    xterm.reset();
    xterm.write(`${screen}\x1b[0m${LAST_ROW}\r\n${after}${HIDE_CURSOR}`);
  }

  xterm.parser.registerCsiHandler({ prefix: "?", final: "l" }, (params) => {
    if (params.includes(1049) && xterm.buffer.active.type === "alternate") {
      lastScreen = serializer.serialize({ excludeModes: true }).split(ALTERNATE_SCREEN).at(-1)!;
      // The exit may be reported before the last output. This runs after the current chunk.
      xterm.write("", restore);
    }
    return false;
  });
  // It only left for a while, such as to open an editor.
  xterm.buffer.onBufferChange(({ type }) => {
    if (type === "alternate") lastScreen = null;
  });

  return () => {
    ended = true;
    xterm.write("", restore);
  };
}

interface TerminalInput {
  send: (data: string) => void;
  /** Sends what came before the session had an ID, and everything after it. */
  connect: (sessionId: string) => void;
}

/**
 * One call at a time, so keys arrive in the order they were typed. Nothing is lost
 * before `connect`: Windows asks the terminal where the cursor is as soon as it
 * opens, and shows nothing until it gets the answer.
 */
function createInput(): TerminalInput {
  let sessionId: string | null = null;
  let pending = "";
  let sending = false;

  async function flush() {
    if (sending || sessionId === null) return;
    sending = true;
    while (pending) {
      const chunk = pending;
      pending = "";
      await writeSession(sessionId, chunk).catch(ignoreClosedSession);
    }
    sending = false;
  }

  return {
    send: (data) => {
      pending += data;
      void flush();
    },
    connect: (id) => {
      sessionId = id;
      void flush();
    },
  };
}

/** Typing or resizing after the process has exited is not an error for the user. */
function ignoreClosedSession(error: unknown) {
  console.debug("session closed:", error);
}
