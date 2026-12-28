import type { IBufferRange, ILink, Terminal as Xterm } from "@xterm/xterm";
import { findPaths, type FoundPath } from "../../api/files";
import { findCandidates, pickLongest, ROWS_AROUND, type Candidate, type Row } from "./paths";

/** The part of a path under the mouse, in cells that count from zero. */
export interface PathLink {
  found: FoundPath;
  /** Line of the file, from a suffix such as `:42`. */
  line: number | null;
  /** The same for every row of a path that takes many. */
  id: string;
  /** Rows of the buffer that the whole path takes. */
  firstRow: number;
  lastRow: number;
  row: number;
  left: number;
  /** Right after the last cell. */
  right: number;
}

interface LinkEvents {
  onHover: (link: PathLink) => void;
  onLeave: () => void;
}

/** Turns the paths in the terminal into links. Returns how to stop. */
export function provideLinks(xterm: Xterm, sessionId: string, events: LinkEvents) {
  const find = createFinder(sessionId);
  const written = writtenLinks(xterm, find, events);
  const plain = plainLinks(xterm, find, events);
  return () => {
    written();
    plain();
  };
}

/** Has a protocol, and not the one of files. A single letter is a disk. */
const OTHER_ADDRESS = /^(?!file:)[a-z][a-z\d+.-]+:/i;
/** A path and the line in it, such as `#L42` or `:42`. */
const ADDRESS = /^(.*?)(?:#L?(\d+)\S*|:(\d+)(?::\d+)?)?$/s;

/** The addresses a program writes for its texts, with the OSC 8 code. */
function writtenLinks(xterm: Xterm, find: Finder, { onHover, onLeave }: LinkEvents) {
  let hovered: object | null = null;
  xterm.options.linkHandler = {
    allowNonHttpProtocols: true,
    hover: (_event, address, range) => {
      hovered = range;
      if (OTHER_ADDRESS.test(address)) return;
      const [, path, hash, suffix] = ADDRESS.exec(address)!;
      const row = range.start.y - 1;
      const left = range.start.x - 1;
      void find([address, path]).then((paths) => {
        const found = paths.get(address) ?? paths.get(path);
        // The mouse may be somewhere else by now.
        if (!found || hovered !== range) return;
        const line = hash ?? suffix ?? writtenLine(xterm, range);
        onHover({
          found,
          line: line ? Number(line) : null,
          id: `${found.path}:${row}:${left}`,
          firstRow: row,
          lastRow: row,
          row,
          left,
          right: range.end.x,
        });
      });
    },
    leave: () => {
      hovered = null;
      onLeave();
    },
    // Without this, xterm asks whether to go to a page that the app then does not open.
    activate: () => {},
  };
  return () => {
    hovered = null;
    xterm.options.linkHandler = null;
  };
}

/** The line may be only in the text, such as in `main.tsx:42`. */
function writtenLine(xterm: Xterm, { start, end }: IBufferRange) {
  const line = xterm.buffer.active.getLine(start.y - 1);
  const inside = line?.translateToString(true, start.x - 1, end.x) ?? "";
  const after = line?.translateToString(true, end.x) ?? "";
  return (/:(\d+)(?::\d+)?$/.exec(inside) ?? /^:(\d+)/.exec(after))?.[1];
}

/** The paths that are just text. */
function plainLinks(xterm: Xterm, find: Finder, { onHover, onLeave }: LinkEvents) {
  /** The last row that xterm asked about. */
  let asked: { y: number; text: string; reply: (links: ILink[] | undefined) => void } | null = null;
  let isHovering = false;

  async function provide(y: number, reply: (links: ILink[] | undefined) => void) {
    const { cells, rows, row } = readAround(xterm, y - 1);
    const request = { y, text: joinTexts(rows), reply };
    asked = request;
    const candidates = findCandidates(rows, row, xterm.cols);
    const paths = await find(candidates.map(({ path }) => path));
    // A late answer would put the links of one row in another.
    if (asked !== request) return;

    const links = pickLongest(candidates, (path) => paths.has(path))
      .map((candidate) => toPathLink(candidate, paths.get(candidate.path)!, { cells, row, y }))
      .map(toLink);
    reply(links.length > 0 ? links : undefined);
  }

  function toLink(link: PathLink): ILink {
    return {
      text: link.found.path,
      range: { start: { x: link.left + 1, y: link.row + 1 }, end: { x: link.right, y: link.row + 1 } },
      hover: () => {
        isHovering = true;
        onHover(link);
      },
      leave: () => {
        isHovering = false;
        onLeave();
      },
      // A plain click belongs to the program. The other ones do not get to xterm.
      activate: () => {},
    };
  }

  const provider = xterm.registerLinkProvider({
    provideLinks: (y, reply) => void provide(y, reply),
  });
  // xterm keeps the links of a row while the mouse is in it, even if the row changes.
  const render = xterm.onRender(({ start, end }) => {
    if (!asked || isHovering) return;
    const { y, text, reply } = asked;
    const row = y - 1 - xterm.buffer.active.viewportY;
    if (row < start - ROWS_AROUND || row > end + ROWS_AROUND) return;
    if (joinTexts(readAround(xterm, y - 1).rows) !== text) void provide(y, reply);
  });
  return () => {
    asked = null;
    provider.dispose();
    render.dispose();
  };
}

/** The part of the path that is in the row. */
function toPathLink(
  { start, end, line }: Candidate,
  found: FoundPath,
  { cells, row, y }: { cells: Cells[]; row: number; y: number },
): PathLink {
  const { text, left, right } = cells[row];
  const firstRow = y - 1 - row + start.row;
  // In the other rows, without the indent and the sides of a box.
  const from = start.row === row ? start.index : text.search(/[^\s│┃]/);
  const to = end.row === row ? end.index : text.replace(/[\s│┃]+$/, "").length - 1;
  return {
    found,
    line,
    id: `${found.path}:${firstRow}:${cells[start.row].left[start.index]}`,
    firstRow,
    lastRow: y - 1 - row + end.row,
    row: y - 1,
    left: left[from],
    right: right[to],
  };
}

/** Which cells each character of the text of a row takes. */
interface Cells {
  text: string;
  left: number[];
  right: number[];
}

function readAround(xterm: Xterm, center: number) {
  const buffer = xterm.buffer.active;
  const first = Math.max(0, center - ROWS_AROUND);
  const cells: Cells[] = [];
  const rows: Row[] = [];
  for (let y = first; y <= center + ROWS_AROUND; y++) {
    const line = buffer.getLine(y);
    if (!line) break;
    const row = readCells(line);
    cells.push(row);
    rows.push({ text: row.text, wrapped: line.isWrapped });
  }
  return { cells, rows, row: center - first };
}

type BufferLine = NonNullable<ReturnType<Xterm["buffer"]["active"]["getLine"]>>;

/**
 * A wide character takes two cells, and one with accents may be many in the text. The
 * cells at the end that nothing was written in are left out, but not the spaces.
 */
function readCells(line: BufferLine): Cells {
  const row: Cells = { text: "", left: [], right: [] };
  let length = line.length;
  while (length > 0 && !line.getCell(length - 1)?.getChars()) length--;
  for (let x = 0; x < length; x++) {
    const cell = line.getCell(x);
    const width = cell?.getWidth() ?? 1;
    if (width === 0) continue;
    const characters = cell?.getChars() || " ";
    row.text += characters;
    for (let index = 0; index < characters.length; index++) {
      row.left.push(x);
      row.right.push(x + width);
    }
  }
  return row;
}

function joinTexts(rows: Row[]) {
  return rows.map(({ text }) => text).join("\n");
}

type Finder = (candidates: string[]) => Promise<Map<string, FoundPath>>;

/** Files appear while the agent works, so what is known does not last. */
const KNOWN_MS = 2_000;

/** Asks for all of them in one call, and only for the ones it does not know. */
function createFinder(sessionId: string): Finder {
  const known = new Map<string, { found: FoundPath | undefined; until: number }>();

  return async (candidates) => {
    const now = Date.now();
    for (const [candidate, { until }] of known) {
      if (until < now) known.delete(candidate);
    }
    const paths = new Map<string, FoundPath>();
    const unknown = new Set<string>();
    for (const candidate of candidates) {
      const entry = known.get(candidate);
      if (!entry) unknown.add(candidate);
      else if (entry.found) paths.set(candidate, entry.found);
    }
    if (unknown.size === 0) return paths;

    try {
      for (const found of await findPaths(sessionId, [...unknown])) {
        paths.set(found.candidate, found);
      }
      for (const candidate of unknown) {
        known.set(candidate, { found: paths.get(candidate), until: Date.now() + KNOWN_MS });
      }
    } catch (error) {
      console.debug("could not look for paths:", error);
    }
    return paths;
  };
}
