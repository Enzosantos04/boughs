import type { Session } from "../../api/sessions";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/** The shortest range that shows where every open session started. */
const RANGES = [
  { length: 2 * HOUR, tick: 20 * MINUTE },
  { length: 8 * HOUR, tick: 2 * HOUR },
  { length: 24 * HOUR, tick: 4 * HOUR },
];

const TRUNK_BOTTOM = 56;
const TRUNK_GAP = 60;
const ROOMY = { first: 60, pitch: 100 };
const COMPACT = { first: 32, pitch: 42 };
/** Below this distance there is no room for the card of a session that needs the user. */
const ROOMY_MIN_PITCH = 96;
const OPEN = { first: 28, pitch: 34, selectedGap: 14, panelGap: 32, trunkGap: 40, minPanel: 280 };
const MIN_TITLE_WIDTH = 220;

export interface Lane {
  session: Session;
  y: number;
  height: number;
  startX: number;
  endX: number;
  /** `false` if the session started before the visible range. */
  startVisible: boolean;
  /** Room for the name above the line. `null` puts it to the right of "Now". */
  titleWidth: number | null;
  /** When the agent was working. */
  working: { from: number; to: number }[];
  /** Where the last status began. */
  statusX: number;
}

export interface TimelineLayout {
  height: number;
  nowX: number;
  trunkY: number;
  compact: boolean;
  lanes: Lane[];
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
  const oldest = Math.min(
    now,
    ...sessions.filter(({ endedAt }) => !endedAt).map(({ createdAt }) => Date.parse(createdAt)),
  );
  const range = RANGES.find(({ length }) => now - oldest < length) ?? RANGES[RANGES.length - 1];
  const toX = (time: number) => nowX - ((now - time) / range.length) * nowX;

  const openIndex = sessions.findIndex(({ id }) => id === openId);
  const rows =
    openIndex >= 0
      ? openRows(sessions.length, openIndex, height)
      : closedRows(sessions.length, height);

  const lanes = sessions.map((session, index) => {
    const start = toX(Date.parse(session.createdAt));
    const startX = Math.max(0, Math.min(start, nowX));
    const end = session.endedAt ? toX(Date.parse(session.endedAt)) : nowX;
    const titleWidth = nowX - startX - 48;
    // Leaves room for the dot of a session that ended before the visible range.
    const endX = Math.max(16, startX, Math.min(end, nowX));
    const hasTitle = (!rows.compact || index === openIndex) && titleWidth >= MIN_TITLE_WIDTH;
    const clamp = (x: number) => Math.max(startX, Math.min(x, endX));
    const xs = session.changes.map(({ at }) => clamp(toX(Date.parse(at))));
    return {
      session,
      y: rows.ys[index],
      height: rows.pitch,
      startX,
      endX,
      startVisible: start >= 0,
      titleWidth: hasTitle ? titleWidth : null,
      working: session.changes.flatMap(({ status }, change) =>
        status === "Working" ? { from: xs[change], to: xs[change + 1] ?? endX } : [],
      ),
      statusX: xs.at(-1) ?? startX,
    };
  });

  return { ...rows, nowX, lanes, ticks: ticks(now, range, toX, nowX) };
}

function closedRows(count: number, available: number) {
  const gaps = Math.max(count - 1, 1);
  const room = available - TRUNK_BOTTOM - TRUNK_GAP - ROOMY.first;
  const fitting = Math.min(ROOMY.pitch, room / gaps);
  const compact = count > 1 && fitting < ROOMY_MIN_PITCH;
  const first = compact ? COMPACT.first : ROOMY.first;
  const pitch = compact ? COMPACT.pitch : fitting;
  const ys = Array.from({ length: count }, (_, index) => first + index * pitch);
  const height = Math.max(available, (ys.at(-1) ?? 0) + TRUNK_GAP + TRUNK_BOTTOM);
  return { ys, pitch, compact, height, trunkY: height - TRUNK_BOTTOM, panel: null };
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
