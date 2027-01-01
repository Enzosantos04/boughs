import type { IBufferCell, IBufferLine, Terminal as Xterm } from "@xterm/xterm";
import { PLACEHOLDER, readMarks } from "./placeholders";
import type { ImageStore } from "./store";

const PLACEHOLDERS = new RegExp(`${PLACEHOLDER}\\p{Mark}*`, "gu");

/** Neighbouring cells of a row, from `start` to before `end`. */
interface Run {
  y: number;
  start: number;
  end: number;
}

/** The visible part of an image, whose first cell would be in this column and row. */
interface Piece {
  id: number;
  column: number;
  row: number;
  runs: Run[];
}

/**
 * Draws the images over the text, in the cells that have placeholders. xterm
 * already moves, clips and erases those, so there is nothing else to follow.
 */
export function createOverlay(xterm: Xterm, images: ImageStore) {
  const canvas = document.createElement("canvas");
  canvas.style.cssText = "position: absolute; top: 0; left: 0; pointer-events: none";
  const context = canvas.getContext("2d")!;
  // Runs after xterm writes a row and before it is painted.
  const hider = new MutationObserver((changes) => {
    for (const { addedNodes } of changes) addedNodes.forEach(hidePlaceholders);
  });
  let started = false;

  function draw(first: number, last: number) {
    const screen = xterm.element?.querySelector<HTMLElement>(".xterm-screen");
    if (!started || !screen?.clientWidth) return;
    if (canvas.parentElement !== screen) attach(screen);
    if (fitTo(screen)) [first, last] = [0, xterm.rows - 1];

    // On whole pixels, so that no line shows between two rows.
    const x = (column: number) => Math.round((column * canvas.width) / xterm.cols);
    const y = (row: number) => Math.round((row * canvas.height) / xterm.rows);
    context.clearRect(0, y(first), canvas.width, y(last + 1) - y(first));
    for (const piece of findPieces(xterm, first, last)) drawPiece(piece, x, y);
  }

  function attach(screen: HTMLElement) {
    screen.append(canvas);
    const rows = screen.querySelector(".xterm-rows");
    if (!rows) return;
    rows.querySelectorAll("span").forEach(hidePlaceholders);
    hider.observe(rows, { childList: true, subtree: true });
  }

  /** Returns whether the size changed, which also erases it. */
  function fitTo({ clientWidth, clientHeight }: HTMLElement) {
    const width = Math.round(clientWidth * devicePixelRatio);
    const height = Math.round(clientHeight * devicePixelRatio);
    if (canvas.width === width && canvas.height === height) return false;
    canvas.width = width;
    canvas.height = height;
    canvas.style.width = `${clientWidth}px`;
    canvas.style.height = `${clientHeight}px`;
    context.imageSmoothingQuality = "high";
    return true;
  }

  function drawPiece(
    { id, column, row, runs }: Piece,
    x: (column: number) => number,
    y: (row: number) => number,
  ) {
    const image = images.find(id);
    if (!image) return;
    const { bitmap } = image;
    const cell = { width: canvas.width / xterm.cols, height: canvas.height / xterm.rows };
    const { columns, rows } = fillGrid(image.grid, bitmap, cell);
    const [left, top] = [x(column), y(row)];
    const [width, height] = [x(column + columns) - left, y(row + rows) - top];
    const scale = Math.min(width / bitmap.width, height / bitmap.height);
    const [drawnWidth, drawnHeight] = [bitmap.width * scale, bitmap.height * scale];

    const visible = new Path2D();
    for (const run of runs) {
      visible.rect(x(run.start), y(run.y), x(run.end) - x(run.start), y(run.y + 1) - y(run.y));
    }
    context.save();
    context.clip(visible);
    context.drawImage(
      bitmap,
      left + (width - drawnWidth) / 2,
      top + (height - drawnHeight) / 2,
      drawnWidth,
      drawnHeight,
    );
    context.restore();
  }

  const rendered = xterm.onRender(({ start, end }) => draw(start, end));
  return {
    /** Before the first image, it does no work. */
    start() {
      started = true;
    },
    dispose() {
      rendered.dispose();
      hider.disconnect();
      canvas.remove();
      // Frees its memory now.
      canvas.width = canvas.height = 0;
    },
  };
}

/** Works out what the program left out from the size of the image. */
function fillGrid(
  { columns, rows }: { columns: number; rows: number },
  image: { width: number; height: number },
  cell: { width: number; height: number },
) {
  if (columns && rows) return { columns, rows };
  const ratio = (image.width * cell.height) / (image.height * cell.width);
  if (columns) return { columns, rows: Math.ceil(columns / ratio) };
  if (rows) return { columns: Math.ceil(rows * ratio), rows };
  return {
    columns: Math.ceil(image.width / cell.width),
    rows: Math.ceil(image.height / cell.height),
  };
}

function findPieces(xterm: Xterm, first: number, last: number) {
  const pieces = new Map<string, Piece>();
  const buffer = xterm.buffer.active;
  const cell = buffer.getNullCell();
  for (let y = first; y <= last; y++) {
    const line = buffer.getLine(buffer.viewportY + y);
    if (line) addPieces(pieces, line, y, cell);
  }
  return pieces.values();
}

interface Placeholder {
  color: number;
  row: number;
  column: number;
  /** The first byte of the image ID. The color has the other three. */
  high: number;
}

function addPieces(pieces: Map<string, Piece>, line: IBufferLine, y: number, cell: IBufferCell) {
  let left: Placeholder | null = null;
  for (let x = 0; x < line.length; x++) {
    const chars = line.getCell(x, cell)?.getChars() ?? "";
    if (!chars.startsWith(PLACEHOLDER)) {
      left = null;
      continue;
    }
    const color = cell.isFgDefault() ? 0 : cell.getFgColor();
    left = readPlaceholder(chars, color, left);

    const id = left.high * 0x1000000 + color;
    const [column, row] = [x - left.column, y - left.row];
    const key = `${id} ${column} ${row}`;
    const piece = pieces.get(key) ?? { id, column, row, runs: [] };
    pieces.set(key, piece);
    const run = piece.runs.at(-1);
    if (run?.y === y && run.end === x) run.end++;
    else piece.runs.push({ y, start: x, end: x + 1 });
  }
}

/** What is missing comes from the placeholder to the left, if they go together. */
function readPlaceholder(chars: string, color: number, left: Placeholder | null): Placeholder {
  const marks = readMarks(chars);
  const before = left?.color === color ? left : null;
  const row = marks[0] ?? before?.row ?? 0;
  const next = before?.row === row ? before.column + 1 : null;
  const column = marks[1] ?? next ?? 0;
  const high = marks[2] ?? (before && next === column ? before.high : 0);
  return { color, row, column, high };
}

/**
 * No font has the placeholder. It would show as a box, with a width that pushes the
 * text after it. Only what is on the page changes: xterm still has the original.
 */
function hidePlaceholders(node: Node) {
  if (!(node instanceof HTMLElement) || !node.textContent.includes(PLACEHOLDER)) return;
  node.textContent = node.textContent.replace(PLACEHOLDERS, " ");
  // xterm set it to make up for the width of the box.
  node.style.letterSpacing = "";
}
