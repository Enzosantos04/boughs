/** One row of the terminal, as text. */
export interface Row {
  text: string;
  /** The terminal broke the line here, so it goes on from the row above as it is. */
  wrapped: boolean;
}

interface Position {
  /** Index in the rows. */
  row: number;
  /** Index in its text. */
  index: number;
}

/** Text that may be a path. Only the disk knows. */
export interface Candidate {
  path: string;
  /** From a suffix such as `:42`. */
  line: number | null;
  start: Position;
  /** The last character, with the suffix. */
  end: Position;
}

/** How many rows a path may take before and after the one under the mouse. */
export const ROWS_AROUND = 4;
/** Paths have spaces, so the words around them are tried too. */
const WORDS_AFTER_ROOT = 10;
const WORDS_BEFORE = 3;
const WORDS_AFTER = 3;
const MAX_LENGTH = 1000;
/** Rust looks at no more than this. */
const MAX_CANDIDATES = 200;

/** Never in a path: quotes, what Windows does not allow, arrows and the drawing of boxes. */
const BARRIER = /["`<>|*“”«»←-⇿─-▟\t]/;
/** May be in a path or right next to it. */
const SOFT = /[,;:()[\]{}='’‘!?#…]/;
const SPACE = /[ \u00a0]/;
/** Right before a path. Claude Code writes `@src/main.tsx` for the files of a message. */
const OPENING = /[@,;:()[\]{}='’‘!?#…]/;
/** Cannot start a path. */
const CLOSING = /[)\]},;:='’‘!?#…-]/;
const URL = /\b(?!file:)[a-z][a-z\d+.-]+:\/\/\S*/gi;
const LINE = /:(\d+)(?::\d+)?(?:-\d+)?|\((\d+)(?:, ?\d+)?\)|#L(\d+)(?:-L?\d+)?/y;

const ROOTED = /^(?:[a-z]:[\\/]|\\\\|~[\\/]|\.{1,2}[\\/]|\/|file:\/\/)/i;
const SEPARATOR = /[\p{L}\p{N}_.~\-)][\\/]|[\\/][\p{L}\p{N}_.@]/u;
/** With a letter, unlike in a version number. */
const EXTENSION = /(?:^|[^\s.\\/])\.(?=\w*[a-z])[\w-]{1,12}$/i;

/**
 * The texts that may be a path and touch the given row. Claude Code breaks long lines on
 * its own, at a space or in the middle of a word, so both ways of joining rows are tried.
 */
export function findCandidates(rows: Row[], row: number, width: number): Candidate[] {
  const lines = rows.map((_, index) => toLine(rows, index));
  const found = new Map<string, Candidate>();

  const add = (candidate: Candidate) => {
    const { path, start, end } = candidate;
    if (end.row < row || found.size >= MAX_CANDIDATES) return;
    found.set(`${start.row}:${start.index}:${end.row}:${end.index}:${path}`, candidate);
  };
  // The row under the mouse first, in case there are too many.
  for (let first = row; first >= Math.max(0, row - ROWS_AROUND); first--) {
    for (const index of starts(lines[first])) {
      grow(lines, { row: first, index }, width, add);
    }
  }
  return [...found.values()];
}

/** The longest ones that exist, without one over another. */
export function pickLongest(candidates: Candidate[], exists: (path: string) => boolean) {
  const picked: Candidate[] = [];
  const longestFirst = candidates
    .filter(({ path }) => exists(path))
    .sort((a, b) => b.path.length - a.path.length);
  for (const candidate of longestFirst) {
    const isFree = picked.every(
      ({ start, end }) => isBefore(candidate.end, start) || isBefore(end, candidate.start),
    );
    if (isFree) picked.push(candidate);
  }
  return picked;
}

interface Line {
  text: string;
  wrapped: boolean;
  /** Without the indent, the empty end and the sides of a box. */
  from: number;
  to: number;
}

function toLine(rows: Row[], row: number): Line {
  const { wrapped } = rows[row];
  // Same length, so that the indexes stay.
  const text = rows[row].text.replace(URL, (url) => "|".repeat(url.length));
  const from = wrapped ? 0 : /^[\s│┃]*/.exec(text)![0].length;
  // The space where the terminal broke the line is part of it.
  const to = rows[row + 1]?.wrapped ? text.length : text.replace(/[\s│┃]+$/, "").length;
  return { text, wrapped, from, to: Math.max(from, to) };
}

function starts({ text, from, to }: Line) {
  const indexes: number[] = [];
  for (let index = from; index < to; index++) {
    const character = text[index];
    if (SPACE.test(character) || BARRIER.test(character) || CLOSING.test(character)) continue;
    const before = index === from ? " " : text[index - 1];
    if (!SPACE.test(before) && !BARRIER.test(before) && !OPENING.test(before)) continue;
    // The rest of `C:/`, which is a path too.
    if (before === ":" && /[\\/]/.test(character)) continue;
    indexes.push(index);
  }
  return indexes;
}

/** Follows the text from a start, and adds what comes before each place where a path may end. */
function grow(lines: Line[], start: Position, width: number, add: (candidate: Candidate) => void) {
  const isRooted = ROOTED.test(lines[start.row].text.slice(start.index));

  const follow = (path: string, { row, index }: Position, words: Words) => {
    const line = lines[row];
    for (; index < line.to; index++) {
      const character = line.text[index];
      if (BARRIER.test(character) || path.length > MAX_LENGTH) return;
      const isSpace = SPACE.test(character);
      // Two in a row are the space between columns.
      if (isSpace && SPACE.test(line.text[index + 1] ?? "")) return;
      if (isSpace) words = nextWord(words, path);
      if (words.left < 0) return;
      path += character;
      if (!isSpace && mayEndBefore(line.text[index + 1])) end(path, { row, index });
    }

    const next = lines[row + 1];
    if (!next || next.to === next.from) return;
    const nextStart = { row: row + 1, index: next.from };
    if (next.wrapped) {
      follow(path, nextStart, words);
      return;
    }
    // Broken in the middle of a word, this row is full.
    if (line.to >= width * 0.6 && line.to >= next.to) follow(path, nextStart, words);
    // Broken at a space, the next word did not fit.
    const word = /^\S*/.exec(next.text.slice(next.from))![0];
    if (line.to + 1 + word.length > width * 0.7) {
      const after = nextWord(words, path);
      if (after.left >= 0) follow(`${path} `, nextStart, after);
    }
  };

  const end = (path: string, { row, index }: Position) => {
    // Windows ignores the dots at the end, so it would find the path with them.
    const trimmed = /(?:^|[\\/])\.\.$/.test(path) ? path : path.replace(/\.+$/, "");
    if (!isPath(trimmed) || /:\d+$/.test(trimmed)) return;
    LINE.lastIndex = index + 1;
    const suffix = trimmed === path ? LINE.exec(lines[row].text) : null;
    const number = suffix && (suffix[1] ?? suffix[2] ?? suffix[3]);
    add({
      path: trimmed,
      line: number ? Number(number) : null,
      start,
      end: { row, index: index - (path.length - trimmed.length) + (suffix?.[0].length ?? 0) },
    });
  };

  follow("", start, { isPath: isRooted, left: isRooted ? WORDS_AFTER_ROOT : WORDS_BEFORE });
}

interface Words {
  /** What came so far is one. */
  isPath: boolean;
  /** How many more to try. */
  left: number;
}

function nextWord(words: Words, path: string): Words {
  if (!words.isPath && isPath(path)) return { isPath: true, left: WORDS_AFTER - 1 };
  return { ...words, left: words.left - 1 };
}

function mayEndBefore(character: string | undefined) {
  return (
    character === undefined ||
    SPACE.test(character) ||
    SOFT.test(character) ||
    BARRIER.test(character)
  );
}

function isPath(text: string) {
  return SEPARATOR.test(text) || EXTENSION.test(text);
}

function isBefore(a: Position, b: Position) {
  return a.row < b.row || (a.row === b.row && a.index < b.index);
}
