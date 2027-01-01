import type { Session } from "../../api/sessions";
import type { Appearance, Density as Spacing, TimelineRange } from "../../api/settings";
import { LANE_SIZES, START_DOTS, helperSize, type LineSize } from "./sizes";
import { isSubagent } from "./subagents";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

interface Range {
  length: number;
  tick: number;
}

const RANGES: Record<TimelineRange, Range> = {
  twoHours: { length: 2 * HOUR, tick: 20 * MINUTE },
  eightHours: { length: 8 * HOUR, tick: 2 * HOUR },
  oneDay: { length: 24 * HOUR, tick: 4 * HOUR },
};

const TRUNK_BOTTOM = 56;

/** Distance from the trunk to the first row, between rows, and under the last. */
export interface Rows {
  first: number;
  pitch: number;
  bottom: number;
}

/** Room under the trunk for the sessions that went back to it. */
const LOOPS: Record<Spacing, Rows> = {
  standard: { first: 62, pitch: 52, bottom: 62 },
  compact: { first: 54, pitch: 46, bottom: 54 },
};
const COMPACT_LOOPS: Rows = { first: 36, pitch: 24, bottom: 28 };
/** Space between two loops in the same row. */
const LOOP_GAP = 12;
const TRUNK_GAP = 60;

/** `dense` is only for groups, when they do not fit in `roomy`. */
export type Density = "roomy" | "dense" | "compact";

interface RowSizes {
  /** From the top to the first row. */
  first: number;
  own: number;
  /** A session that another one started. */
  helper: number;
  /** After a group, to tell it apart from what comes next. */
  gap: number;
}

/** By the density that the user chose, and then by what fits in the window. */
const ROWS: Record<Spacing, Record<Density, RowSizes>> = {
  standard: {
    roomy: { first: 60, own: 100, helper: 66, gap: 16 },
    dense: { first: 48, own: 74, helper: 46, gap: 20 },
    compact: { first: 32, own: 42, helper: 34, gap: 0 },
  },
  compact: {
    roomy: { first: 50, own: 84, helper: 56, gap: 12 },
    dense: { first: 42, own: 64, helper: 42, gap: 14 },
    compact: { first: 28, own: 36, helper: 30, gap: 0 },
  },
};
/** With less than this there is no room for the card of a session that needs the user. */
const ROOMY_MIN_ROW: Record<Spacing, number> = { standard: 96, compact: 80 };
/** What a row with its texts below each other grows with larger text. */
const LARGER_TEXT = 10;
/** Sessions that another one started this close to each other share a stem. */
const STEM_SPAN = 40;
/** From the end of a curve to the first stem that leaves the line. */
const STEM_GAP = 8;
/**
 * With a session open, the view moves along the lines until only their ends are
 * left, and the panel takes the rest.
 */
const OPEN = { ends: 40, names: { share: 0.18, min: 176, max: 260 } };
/** With a session open, how far each level of a group goes to the right. */
export const TREE_INDENT = 26;
const MIN_TITLE_WIDTH = 220;
/** How far from its time a line may start, to be seen apart from the others. */
const MAX_SHIFT = 120;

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
  /** The line it leaves: the trunk or, if another session started it, that one. */
  originY: number;
  /** How many sessions are between it and the trunk. */
  depth: number;
  size: LineSize;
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
  density: Density;
  lanes: Lane[];
  loops: Loop[];
  ticks: { x: number; time: number }[];
  /** What changes with a session open. */
  open: {
    /** How far the view moves along the lines. */
    shift: number;
    /** Where the names end and the panel starts. */
    namesEnd: number;
    panelWidth: number;
  };
}

interface LayoutInput {
  /** Oldest first, so that no line crosses another. */
  sessions: Session[];
  openId: string | null;
  range: TimelineRange;
  width: number;
  height: number;
  now: number;
  appearance?: Pick<Appearance, "density" | "textSize">;
}

export function computeLayout({
  sessions,
  openId,
  range,
  width,
  height,
  now,
  appearance: { density: spacing, textSize } = { density: "standard", textSize: "standard" },
}: LayoutInput): TimelineLayout {
  const nowX = Math.round(width - Math.min(376, Math.max(260, width * 0.294)));
  const { share, min, max } = OPEN.names;
  const names = Math.round(Math.min(max, Math.max(min, width * share)));
  const scale = createScale({ range, now, left: 0, nowX });

  const ownLines = byOrigin(withOwnLine(sessions, openId, scale), scale);
  const depths = depthsOf(ownLines);
  const hasOpenLine = ownLines.some(({ id }) => id === openId);
  const loops = placeLoops(
    sessions.filter(({ id }) => id !== openId),
    scale,
  );
  const loopRows = Math.max(0, ...loops.map(({ row }) => row + 1));
  const { heights, ...rows } = placeRows({
    depths,
    available: height,
    loopRows,
    spacing,
    extra: textSize === "larger" ? LARGER_TEXT : 0,
  });
  const compact = rows.density === "compact";

  const originY = origins(ownLines, rows.ys, rows.trunkY);
  const lines = placeLines(ownLines, scale, compact ? "compact" : "roomy");
  const lanes = lines.map((line, index) => {
    const titleWidth = nowX - line.startX - 48;
    const hasTitle = !compact && !hasOpenLine && titleWidth >= MIN_TITLE_WIDTH;
    return {
      ...line,
      y: rows.ys[index],
      originY: originY[index],
      depth: depths[index],
      size: compact ? "compact" : sizeAt(depths[index], "roomy"),
      height: heights[index],
      titleWidth: hasTitle ? titleWidth : null,
    };
  });

  const { first, pitch } = compact ? COMPACT_LOOPS : LOOPS[spacing];
  return {
    ...rows,
    nowX,
    lanes,
    loops: loops.map(({ row, ...loop }) => ({ ...loop, y: rows.trunkY + first + row * pitch })),
    ticks: scale.ticks,
    open: {
      shift: nowX - OPEN.ends,
      namesEnd: nowX + names,
      panelWidth: width - OPEN.ends - names,
    },
  };
}

/**
 * A merged session only gets a line of its own while it is open, or next to the
 * one that started it, until the merge leaves the visible range.
 */
function withOwnLine(sessions: Session[], openId: string | null, scale: Scale) {
  const shown = new Set<string>();
  // Whoever started a session is older, and comes before it.
  return sessions.filter((session) => {
    const { id, mergedAt, endedAt, parentId } = session;
    const inGroup =
      mergedAt !== null &&
      parentId !== null &&
      shown.has(parentId) &&
      // While it is open, it stays until it is closed.
      (endedAt === null || scale.toX(Date.parse(mergedAt)) >= scale.left);
    // They only show next to their session.
    const isLeftOver = isSubagent(session) && !(parentId !== null && shown.has(parentId));
    const isShown = !isLeftOver && (!mergedAt || id === openId || inGroup);
    if (isShown) shown.add(id);
    return isShown;
  });
}

/**
 * Puts the sessions that another one started right under it, each with its own.
 * The newest stem comes first, and the rest go from the oldest to the newest, so
 * no line crosses another.
 */
export function byOrigin(sessions: Session[], scale: Scale) {
  const ids = new Set(sessions.map(({ id }) => id));
  const isChild = ({ parentId }: Session) => parentId !== null && ids.has(parentId);
  const withChildren = (session: Session): Session[] => [
    session,
    ...stemsOf(session.id, sessions, scale).reverse().flat().flatMap(withChildren),
  ];
  return sessions.filter((session) => !isChild(session)).flatMap(withChildren);
}

/** The sessions that one started, oldest first, together if they share a stem. */
function stemsOf(id: string, sessions: Session[], { toX }: Scale) {
  const startX = ({ createdAt }: Session) => toX(Date.parse(createdAt));
  const started = sessions
    .filter(({ parentId }) => parentId === id)
    .sort((a, b) => Date.parse(a.createdAt) - Date.parse(b.createdAt));
  const stems: Session[][] = [];
  for (const session of started) {
    const stem = stems.at(-1);
    if (stem && startX(session) - startX(stem[0]) <= STEM_SPAN) stem.push(session);
    else stems.push([session]);
  }
  return stems;
}

/** Takes the order of `byOrigin`, where a session comes after the one that started it. */
function depthsOf(sessions: Session[]) {
  const depths = new Map<string, number>();
  return sessions.map(({ id, parentId }) => {
    const above = parentId === null ? undefined : depths.get(parentId);
    const depth = above === undefined ? 0 : above + 1;
    depths.set(id, depth);
    return depth;
  });
}

function sizeAt(depth: number, size: LineSize) {
  return depth > 0 ? helperSize(size) : size;
}

/** Where each line starts from. `ys` has the position of each session. */
export function origins(sessions: Session[], ys: number[], trunkY: number) {
  return sessions.map(({ parentId }) => {
    const parent = sessions.findIndex(({ id }) => id === parentId);
    return parent >= 0 ? ys[parent] : trunkY;
  });
}

export function createScale({
  range: name,
  now,
  left,
  nowX,
}: {
  range: TimelineRange;
  now: number;
  left: number;
  nowX: number;
}): Scale {
  const range = RANGES[name];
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

/**
 * Lines of sessions with a row of their own, in the order of `byOrigin`. One that
 * has just started is already long enough to show its curve. Those that start
 * together stay apart, unless they share a stem.
 */
export function placeLines(sessions: Session[], scale: Scale, size: LineSize): Line[] {
  const apart = 2 * START_DOTS[size] + 4;
  const depths = depthsOf(sessions);
  const sizes = new Map(
    sessions.map(({ id }, index) => [id, LANE_SIZES[sizeAt(depths[index], size)]]),
  );
  const stems = [
    ...sessions.filter((_, index) => depths[index] === 0).map((session) => [session]),
    ...sessions.flatMap(({ id }) => stemsOf(id, sessions, scale)),
  ]
    // Of two with the same time, the first one is the oldest.
    .reverse()
    .sort(([a], [b]) => Date.parse(b.createdAt) - Date.parse(a.createdAt));

  const lines = new Map<string, Line>();
  let limit = Infinity;
  /** By session: the first stem that leaves its line. */
  const firstStem = new Map<string, number>();
  for (const stem of stems) {
    const members = stem.map((session) => {
      const line = placeLine(session, scale);
      const { curve, dot } = sizes.get(session.id) ?? LANE_SIZES[size];
      const stemX = firstStem.get(session.id) ?? Infinity;
      const latest = Math.min(line.endX - curve - dot - 12, stemX - curve - STEM_GAP);
      return { line, latest };
    });
    const [{ line: oldest }] = members;
    const wanted = Math.min(oldest.startX, limit, ...members.map(({ latest }) => latest));
    const startX = Math.max(scale.left, oldest.startX - MAX_SHIFT, wanted);
    for (const { line } of members) {
      lines.set(line.session.id, { ...line, startX, startVisible: oldest.startVisible });
    }
    const { parentId } = oldest.session;
    if (parentId) firstStem.set(parentId, startX);
    limit = startX - apart;
  }
  return sessions.flatMap(({ id }) => lines.get(id) ?? []);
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
    // Went back to the session that started it, not to the trunk.
    if (session.parentId) return [];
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

/** The first density where everything fits. The last one scrolls. */
function placeRows({
  depths,
  available,
  loopRows,
  spacing,
  extra,
}: {
  depths: number[];
  available: number;
  loopRows: number;
  spacing: Spacing;
  /** Height that the texts of each row need over the usual. */
  extra: number;
}) {
  const sizesOf = (density: Density): RowSizes => {
    const { own, helper, ...others } = ROWS[spacing][density];
    return { ...others, own: own + extra, helper: helper + extra };
  };
  const hasGroups = depths.some((depth) => depth > 0);
  const room = available - TRUNK_GAP - loopRoom(loopRows, LOOPS[spacing]);
  const roomySizes = sizesOf("roomy");
  const roomy = stackRows(depths, roomySizes);
  // Rows can lose a little before the density changes.
  const excess = Math.max(0, roomy.last - room);
  const own = roomySizes.own - excess / Math.max(roomy.ownRows, 1);
  const candidates: [Density, RowSizes][] = [
    ["roomy", { ...roomySizes, own: Math.max(own, ROOMY_MIN_ROW[spacing] + extra) }],
    ...(hasGroups ? [["dense", sizesOf("dense")] as [Density, RowSizes]] : []),
  ];
  const fitting =
    depths.length > 1
      ? candidates.find(([, sizes]) => stackRows(depths, sizes).last <= room + 0.5)
      : candidates[0];
  const [density, sizes] = fitting ?? ["compact" as const, ROWS[spacing].compact];

  const { ys, heights, last } = stackRows(depths, sizes);
  const bottom = loopRoom(loopRows, density === "compact" ? COMPACT_LOOPS : LOOPS[spacing]);
  const height = Math.max(available, last + TRUNK_GAP + bottom);
  return { ys, heights, density, height, trunkY: height - bottom };
}

/** The middle of each row. */
function stackRows(depths: number[], { first, own, helper, gap }: RowSizes) {
  const heights = depths.map((depth) => (depth > 0 ? helper : own));
  let y = first;
  /** How many whole rows of `own` are between the first middle and the last. */
  let ownRows = 0;
  const ys = depths.map((depth, index) => {
    if (index === 0) return y;
    const afterGroup = depth === 0 && depths[index - 1] > 0;
    y += (heights[index - 1] + heights[index]) / 2 + (afterGroup ? gap : 0);
    ownRows += (Number(depths[index - 1] === 0) + Number(depth === 0)) / 2;
    return y;
  });
  return { ys, heights, last: ys.at(-1) ?? 0, ownRows };
}

/** Marks on round local times, such as 14:20 and 14:40. */
function ticks(
  now: number,
  { length, tick }: Range,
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
