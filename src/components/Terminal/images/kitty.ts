/** A command of the Kitty graphics protocol, such as one that sends an image. */
export interface KittyCommand {
  /** What each letter was set to. */
  keys: Map<string, string>;
  /** Usually part of an image, in base64. */
  payload: Uint8Array;
  /** The payload did not fit and was thrown away. */
  tooBig: boolean;
}

/** The same limit holds for an image that comes in several commands. */
export const MAX_PAYLOAD = 32 * 1024 * 1024;

const ESC = 0x1b;
const EMPTY = new Uint8Array();

/**
 * Takes the image commands out of what a program prints. xterm would skip them.
 *
 * Works on bytes, because a chunk may end anywhere, even in the middle of a
 * letter. Gives back the text and the commands in the order they came.
 */
export function createKittyFilter() {
  /** An end of chunk that only makes sense with the next one. */
  let held = EMPTY;
  /** The command that is still coming. */
  let command: PendingCommand | null = null;

  /** Reads text until the first command. Returns where it stopped. */
  function readText(bytes: Uint8Array, start: number, output: (Uint8Array | KittyCommand)[]) {
    const { at, whole } = findCommand(bytes, start);
    if (at > start) output.push(bytes.subarray(start, at));
    if (!whole) {
      held = bytes.slice(at);
      return bytes.length;
    }
    command = createPending();
    return at + 3;
  }

  /** Reads the command that is coming. Returns where it stopped. */
  function readCommand(
    pending: PendingCommand,
    bytes: Uint8Array,
    start: number,
    output: (Uint8Array | KittyCommand)[],
  ) {
    let end = start;
    while (end < bytes.length && isPrintable(bytes[end])) end++;
    pending.add(bytes.subarray(start, end));
    if (end === bytes.length) return end;
    if (bytes[end] === ESC && end + 1 === bytes.length) {
      held = bytes.slice(end);
      return bytes.length;
    }
    command = null;
    // Anything else means that it was cut short, and what follows is text again.
    if (bytes[end] !== ESC || bytes[end + 1] !== 0x5c /* \ */) return end;
    output.push(pending.finish());
    return end + 2;
  }

  return (chunk: Uint8Array) => {
    const bytes = held.length ? join([held, chunk]) : chunk;
    held = EMPTY;
    const output: (Uint8Array | KittyCommand)[] = [];
    let at = 0;
    while (at < bytes.length) {
      at = command ? readCommand(command, bytes, at, output) : readText(bytes, at, output);
    }
    return output;
  };
}

/** Where `ESC _ G` is. If not whole, the chunk ends there and it may still be one. */
function findCommand(bytes: Uint8Array, start: number) {
  let at = bytes.indexOf(ESC, start);
  for (; at !== -1; at = bytes.indexOf(ESC, at + 1)) {
    if (at + 1 === bytes.length) return { at, whole: false };
    if (bytes[at + 1] !== 0x5f /* _ */) continue;
    if (at + 2 === bytes.length) return { at, whole: false };
    if (bytes[at + 2] === 0x47 /* G */) return { at, whole: true };
  }
  return { at: bytes.length, whole: false };
}

type PendingCommand = ReturnType<typeof createPending>;

/** Past the limit, it only keeps the start, which has the keys. */
function createPending() {
  let parts: Uint8Array[] = [];
  let size = 0;
  let tooBig = false;

  return {
    add(part: Uint8Array) {
      if (tooBig || !part.length) return;
      parts.push(part);
      size += part.length;
      if (size <= MAX_PAYLOAD) return;
      tooBig = true;
      parts = [join(parts).slice(0, 1024)];
    },
    finish: () => parseCommand(join(parts), tooBig),
  };
}

function parseCommand(bytes: Uint8Array, tooBig: boolean): KittyCommand {
  const separator = bytes.indexOf(0x3b /* ; */);
  const end = separator === -1 ? bytes.length : separator;
  const keys = new Map<string, string>();
  for (const pair of new TextDecoder().decode(bytes.subarray(0, end)).split(",")) {
    const equals = pair.indexOf("=");
    if (equals > 0) keys.set(pair.slice(0, equals), pair.slice(equals + 1));
  }
  return { keys, payload: tooBig ? EMPTY : bytes.subarray(end + 1), tooBig };
}

function isPrintable(byte: number) {
  return byte >= 0x20 && byte < 0x7f;
}

export function join(parts: Uint8Array[]) {
  if (parts.length === 1) return parts[0];
  const whole = new Uint8Array(parts.reduce((size, part) => size + part.length, 0));
  let at = 0;
  for (const part of parts) {
    whole.set(part, at);
    at += part.length;
  }
  return whole;
}
