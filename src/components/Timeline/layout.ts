import type { Session } from "../../api/sessions";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

const RANGES = [
  { length: 2 * HOUR, tick: 20 * MINUTE },
  { length: 8 * HOUR, tick: 2 * HOUR },
  { length: 24 * HOUR, tick: 4 * HOUR },
];

const TRUNK_BOTTOM = 56;

/** Distance from the trunk to the first row, between rows, and under the last. */
export interface Rows {
  first: number;
  pitch: number;
  bottom: number;
}

/** Room under the trunk for the sessions that went back to it. */
const LOOPS: Rows = { first: 62, pitch: 52, bottom: 62 };
const COMPACT_LOOPS: Rows = { first: 36, pitch: 24, bottom: 28 };
/** Space between two loops in the same row. */
const LOOP_GAP = 12;
const TRUNK_GAP = 60;
const ROOMY = { first: 60, pitch: 100 };
const COMPACT = { first: 32, pitch: 42 };
/** Below this distance there is no room for the card of a session that needs the user. */
const ROOMY_MIN_PITCH = 96;
const OPEN = { first: 28, pitch: 34, selectedGap: 14, panelGap: 32, trunkGap: 40, minPanel: 280 };
const MIN_TITLE_WIDTH = 220;

/** The line of a session. */
export interface Line {
  session: Session;
  startX: number;
  endX: number;
  /** `false` if the session started before the visible range. */
  startVisible: boolean;
  /** When the agent was working. */
  working: { from: number; to: number }[];
  /** Where the last status began. */
  statusX: number;
}

export interface Lane extends Line {
  y: number;
  height: number;
  /** Room for the name above the line. `null` puts it to the right of "Now". */
  titleWidth: number | null;
}

/** A merged session: leaves the trunk and returns to it, below. */
export interface Loop extends Line {
  y: number;
}

/** Turns times into positions, from the start of the visible range to "Now". */
export interface Scale {
  left: number;
  nowX: number;
  toX: (time: number) => number;
  ticks: { x: number; time: number }[];
}

export interface TimelineLayout {
  height: number;
  nowX: number;
  trunkY: number;
  compact: boolean;
  lanes: Lane[];
  loops: Loop[];
  ticks: { x: number; time: number }[];
  /** Where the open session's terminal goes. */
  panel: { top: number; height: number } | null;
}

interface LayoutInput {
  /** Oldest first, so that no line crosses another. */
  sessions: Session[];
  openId: string | null;
  width: number;
  height: number;
  now: number;
}

export function computeLayout({ sessions, openId, width, height, now }: LayoutInput): TimelineLayout {
  const nowX = Math.round(width - Math.min(376, Math.max(260, width * 0.294)));
  const scale = createScale({ sessions, now, left: 0, nowX });

  // A merged session only gets a line of its own while it is open.
  const ownLines = sessions.filter(({ id, mergedAt }) => !mergedAt || id === openId);
  const openIndex = ownLines.findIndex(({ id }) => id === openId);
  // The terminal needs the room of the loops.
  const loops = openIndex >= 0 ? [] : placeLoops(sessions, scale);
  const rows =
    openIndex >= 0
      ? openRows(ownLines.length, openIndex, height)
      : closedRows(ownLines.length, height, Math.max(0, ...loops.map(({ row }) => row + 1)));

  const lanes = ownLines.map((session, index) => {
    const line = placeLine(session, scale);
    const titleWidth = nowX - line.startX - 48;
    const hasTitle = (!rows.compact || index === openIndex) && titleWidth >= MIN_TITLE_WIDTH;
    return {
      ...line,
      y: rows.ys[index],
      height: rows.pitch,
      titleWidth: hasTitle ? titleWidth : null,
    };
  });

  const { first, pitch } = rows.compact ? COMPACT_LOOPS : LOOPS;
  return {
    ...rows,
    nowX,
    lanes,
    loops: loops.map(({ row, ...loop }) => ({ ...loop, y: rows.trunkY + first + row * pitch })),
    ticks: scale.ticks,
  };
}

/** The shortest range that shows where every open session started. */
export function createScale({
  sessions,
  now,
  left,
  nowX,
}: {
  sessions: Session[];
  now: number;
  left: number;
  nowX: number;
}): Scale {
  const open = sessions.filter(({ endedAt, mergedAt }) => !endedAt && !mergedAt);
  const oldest = Math.min(now, ...open.map(({ createdAt }) => Date.parse(createdAt)));
  const range = RANGES.find(({ length }) => now - oldest < length) ?? RANGES[RANGES.length - 1];
  const toX = (time: number) => nowX - ((now - time) / range.length) * (nowX - left);
  return { left, nowX, toX, ticks: ticks(now, range, toX, nowX) };
}

export function placeLine(session: Session, { left, nowX, toX }: Scale): Line {
  const start = toX(Date.parse(session.createdAt));
  const startX = Math.max(left, Math.min(start, nowX));
  const endedAt = session.mergedAt ?? session.endedAt;
  const end = endedAt ? toX(Date.parse(endedAt)) : nowX;
  // Leaves room for the dot of a session that ended before the visible range.
  const endX = Math.max(left + 16, startX, Math.min(end, nowX));
  return {
    session,
    startX,
    endX,
    startVisible: start >= left,
    ...progress(session, toX, startX, endX),
  };
}

/** Where the agent worked and where the last status began, within the line. */
function progress(
  { changes }: Session,
  toX: (time: number) => number,
  startX: number,
  endX: number,
) {
  const xs = changes.map(({ at }) => Math.max(startX, Math.min(toX(Date.parse(at)), endX)));
  return {
    working: changes.flatMap(({ status }, change) =>
      status === "Working" ? { from: xs[change], to: xs[change + 1] ?? endX } : [],
    ),
    statusX: xs.at(-1) ?? startX,
  };
}

/** Each loop goes in the first row where it does not overlap another. */
export function placeLoops(sessions: Session[], scale: Scale) {
  const rowEnds: number[] = [];
  return sessions.flatMap((session) => {
    // Merged before the visible range.
    if (!session.mergedAt || scale.toX(Date.parse(session.mergedAt)) < scale.left) return [];
    const line = placeLine(session, scale);
    const free = rowEnds.findIndex((rowEnd) => rowEnd + LOOP_GAP <= line.startX);
    const row = free >= 0 ? free : rowEnds.length;
    rowEnds[row] = line.endX;
    return { ...line, row };
  });
}

function loopRoom(rows: number, { first, pitch, bottom }: Rows) {
  return rows > 0 ? first + (rows - 1) * pitch + bottom : TRUNK_BOTTOM;
}

function closedRows(count: number, available: number, loopRows: number) {
  const gaps = Math.max(count - 1, 1);
  const room = available - loopRoom(loopRows, LOOPS) - TRUNK_GAP - ROOMY.first;
  const fitting = Math.min(ROOMY.pitch, room / gaps);
  const compact = count > 1 && fitting < ROOMY_MIN_PITCH;
  const first = compact ? COMPACT.first : ROOMY.first;
  const pitch = compact ? COMPACT.pitch : fitting;
  const ys = Array.from({ length: count }, (_, index) => first + index * pitch);
  const bottom = loopRoom(loopRows, compact ? COMPACT_LOOPS : LOOPS);
  const height = Math.max(available, (ys.at(-1) ?? 0) + TRUNK_GAP + bottom);
  return { ys, pitch, compact, height, trunkY: height - bottom, panel: null };
}

/** The other sessions shrink to make room for the terminal. */
function openRows(count: number, openIndex: number, available: number) {
  const { first, pitch, selectedGap, panelGap, trunkGap, minPanel } = OPEN;
  const selectedY = first + openIndex * pitch + (openIndex > 0 ? selectedGap : 0);
  const top = selectedY + panelGap;
  const below = (count - 1 - openIndex) * pitch + trunkGap + TRUNK_BOTTOM;
  const height = Math.max(available, top + minPanel + below);
  const panel = { top, height: height - below - top };
  const ys = Array.from({ length: count }, (_, index) => {
    if (index < openIndex) return first + index * pitch;
    if (index === openIndex) return selectedY;
    return top + panel.height + (index - openIndex) * pitch;
  });
  return { ys, pitch, compact: true, height, trunkY: height - TRUNK_BOTTOM, panel };
}

/** Marks on round local times, such as 14:20 and 14:40. */
function ticks(
  now: number,
  { length, tick }: (typeof RANGES)[number],
  toX: (time: number) => number,
  nowX: number,
) {
  const offset = new Date(now).getTimezoneOffset() * MINUTE;
  const first = Math.ceil((now - length - offset) / tick) * tick + offset;
  const marks = [];
  for (let time = first; time < now; time += tick) {
    const x = Math.round(toX(time));
    // Too close to "Now", the labels would overlap.
    if (x <= nowX - 48) marks.push({ x, time });
  }
  return marks;
}
