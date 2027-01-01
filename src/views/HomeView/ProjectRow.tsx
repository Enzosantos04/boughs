import type { PointerEvent } from "react";
import type { RecentProject } from "../../api/projects";
import type { Session, SessionStatus } from "../../api/sessions";
import { LaneDrawing } from "../../components/Timeline/LaneDrawing";
import { byOrigin, origins, placeLines, placeLoops, type Scale } from "../../components/Timeline/layout";
import { LoopDrawing } from "../../components/Timeline/LoopDrawing";
import { withSubagents } from "../../components/Timeline/subagents";
import {
  folderName,
  formatMoment,
  helpersAtWork,
  openedSentence,
  sessionTitle,
  statusSentence,
} from "../../format";
import { useSessionColors } from "../../hooks/useSessionColors";
import { useSettings } from "../../hooks/useSettings";
import { text } from "../../i18n";
import styles from "./ProjectRow.module.css";

/** Lanes get closer together when they would take more than this. */
const MAX_LANES_HEIGHT = 200;
const ROWS = {
  standard: { first: 24, pitch: 20, trunkGap: 28, minTrunkY: 68, bottom: 32 },
  compact: { first: 20, pitch: 17, trunkGap: 24, minTrunkY: 60, bottom: 26 },
};
/** For the name and the path of the project, over the trunk, and the summary. */
const LARGER_TEXT = 6;
const LOOPS = { first: 18, pitch: 12, bottom: 18 };

const COUNTS: [SessionStatus, (count: number) => string][] = [
  ["NeedsYou", (count) => text.needsYouCount(count)],
  ["Failed", (count) => text.failedCount(count)],
  ["Starting", (count) => text.startingCount(count)],
  ["Working", (count) => text.workingCount(count)],
  ["Done", (count) => text.finishedCount(count)],
];

interface ProjectRowProps {
  project: RecentProject;
  /** Oldest first. */
  sessions: Session[];
  scale: Scale;
  width: number;
  now: number;
  selected: boolean;
  dragged: boolean;
  /** How far it is from its place, while one of them is dragged. */
  offset: number;
  /** Shows a line above it. */
  divided: boolean;
  autoFocus: boolean;
  disabled: boolean;
  onSelect: () => void;
  onOpen: () => void;
  onRemove: () => void;
  onGrab: (event: PointerEvent<HTMLElement>) => void;
}

export function ProjectRow({
  project,
  sessions,
  scale,
  width,
  now,
  selected,
  dragged,
  offset,
  divided,
  autoFocus,
  disabled,
  onSelect,
  onOpen,
  onRemove,
  onGrab,
}: ProjectRowProps) {
  const { nowX, left } = scale;
  const colorOf = useSessionColors(sessions);
  const { density, textSize } = useSettings().appearance;
  const { first, trunkGap, ...sizes } = ROWS[density];
  const extra = textSize === "larger" ? LARGER_TEXT : 0;
  const minTrunkY = sizes.minTrunkY + extra;
  const name = folderName(project.path);
  const waiting = waitingFirst(sessions);
  const rows = withSubagents(sessions.filter(({ mergedAt }) => !mergedAt));

  // Sessions that ended before the visible range are only counted.
  const visible = byOrigin(
    rows.filter(
      ({ mergedAt, endedAt }) =>
        !mergedAt && (!endedAt || scale.toX(Date.parse(endedAt)) >= left),
    ),
    scale,
  );
  const gaps = Math.max(visible.length - 1, 0);
  const pitch = Math.min(sizes.pitch, MAX_LANES_HEIGHT / Math.max(gaps, 1));
  const lanes = placeLines(visible, scale, "mini").map((line, index) => ({
    ...line,
    y: first + index * pitch,
  }));
  const trunkY =
    lanes.length > 0
      ? Math.max(minTrunkY, first + gaps * pitch + trunkGap)
      : minTrunkY;
  const originY = origins(
    visible,
    lanes.map(({ y }) => y),
    trunkY,
  );
  const loops = placeLoops(sessions, scale).map(({ row, ...loop }) => ({
    ...loop,
    y: trunkY + LOOPS.first + row * LOOPS.pitch,
  }));
  const lowest = Math.max(...loops.map(({ y }) => y));
  const height = loops.length > 0 ? lowest + LOOPS.bottom : trunkY + sizes.bottom + extra;

  return (
    <li
      className={styles.item}
      data-selected={selected || undefined}
      data-dragged={dragged || undefined}
      data-divided={divided || undefined}
      style={offset ? { translate: `0 ${offset}px` } : undefined}
    >
      <button
        type="button"
        className={styles.row}
        data-project
        style={{ height }}
        autoFocus={autoFocus}
        disabled={disabled}
        title={project.path}
        aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown Delete"
        // The pointer and the arrow keys move the same selection.
        onPointerMove={(event) => {
          if (!selected) event.currentTarget.focus({ preventScroll: true });
        }}
        onFocus={onSelect}
        onClick={onOpen}
      >
        <svg className={styles.drawing} width={width} height={height} aria-hidden>
          {scale.ticks.map(({ x, time }) => (
            <line key={time} className={styles.grid} x1={x} x2={x} y1={0} y2={height} />
          ))}
          <line className={styles.nowLine} x1={nowX} x2={nowX} y1={0} y2={height} />
        </svg>
        <span className={styles.trunk} style={{ top: trunkY, width: nowX - 16 }}>
          <span className={styles.branch}>{project.isPlain ? text.withoutGit : project.branch}</span>
        </span>
        <svg className={styles.drawing} width={width} height={height} aria-hidden>
          {lanes.map((lane, index) => (
            <g key={lane.session.id} style={colorOf(lane.session)}>
              <LaneDrawing
                lane={lane}
                originY={originY[index]}
                left={left}
                size="mini"
                highlighted={lane.session === waiting[0]}
                waiting={
                  lane.session.status === "Done" && helpersAtWork(lane.session.id, rows) > 0
                }
              />
            </g>
          ))}
          {loops.map((loop) => (
            <LoopDrawing
              key={loop.session.id}
              loop={loop}
              trunkY={trunkY}
              left={left}
              size="mini"
            />
          ))}
        </svg>
        <span className={styles.project} style={{ width: left - 24 }}>
          <span className={styles.name}>{name}</span>
          <span className={styles.path}>{project.shortPath}</span>
        </span>
        <span className={styles.summary} style={{ left: nowX + 24 }}>
          <Summary project={project} sessions={sessions} waiting={waiting} now={now} />
        </span>
      </button>
      {selected && (
        <button
          type="button"
          className={styles.handle}
          // The arrow keys move the row too.
          tabIndex={-1}
          disabled={disabled}
          title={dragged ? undefined : text.moveProject}
          aria-label={`${text.moveProject}: ${name}`}
          // The focus stays in the row.
          onMouseDown={(event) => event.preventDefault()}
          onPointerDown={onGrab}
        >
          <svg width="6" height="10" viewBox="0 0 6 10" aria-hidden>
            {[1, 5, 9].map((y) => (
              <path key={y} d={`M1 ${y}h0M5 ${y}h0`} />
            ))}
          </svg>
        </button>
      )}
      {selected && !dragged && (
        <div className={styles.actions}>
          <button
            type="button"
            className={styles.remove}
            disabled={disabled}
            title={text.removeProject}
            aria-label={`${text.removeProject}: ${name}`}
            onClick={onRemove}
          >
            <svg width="9" height="9" viewBox="0 0 9 9" aria-hidden>
              <path d="M.5.5l8 8M8.5.5l-8 8" />
            </svg>
          </button>
          {/* Part of the row, which opens with a click anywhere. */}
          <span className={styles.open} aria-hidden>
            {text.open}
            <svg width="13" height="10" viewBox="0 0 13 10">
              <path
                d="M4 3.5L1 6.5l3 3M1.5 6.5H9a3 3 0 0 0 0-6H7"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.3"
              />
            </svg>
          </span>
        </div>
      )}
    </li>
  );
}

function Summary({
  project,
  sessions,
  waiting,
  now,
}: {
  project: RecentProject;
  sessions: Session[];
  waiting: Session[];
  now: number;
}) {
  if (project.branch === null && !project.isPlain) {
    return <span className={styles.muted}>{text.projectUnavailable}</span>;
  }
  const counts = COUNTS.flatMap(([status, label]) => {
    // The session named in the summary is not counted again.
    const count = sessions.filter(
      (session) => session.status === status && !session.mergedAt && session !== waiting[0],
    ).length;
    return count > 0 ? [label(count)] : [];
  });
  if (waiting.length > 0) {
    return (
      <>
        <span className={styles.waiting} data-status={waiting[0].status}>
          {statusSentence(waiting[0], now)}
        </span>
        <span className={styles.muted}>{sessionTitle(waiting[0])}</span>
        {counts.length > 0 && (
          <span className={`${styles.muted} ${styles.counts}`}>{counts.join(", ")}</span>
        )}
      </>
    );
  }
  if (counts.length > 0) {
    return counts.map((count, index) => (
      <span key={count} className={index > 0 ? styles.muted : undefined}>
        {count}
      </span>
    ));
  }
  return (
    <>
      <span className={styles.muted}>{text.nothingRunning}</span>
      <span className={styles.muted}>{lastActivity(project, sessions, now)}</span>
    </>
  );
}

/** Sessions that need the user, with the one that waits the longest first. */
function waitingFirst(sessions: Session[]) {
  const since = ({ changes, createdAt }: Session) => changes.at(-1)?.at ?? createdAt;
  const inOrder = (status: SessionStatus) =>
    sessions
      .filter((session) => session.status === status)
      .sort((a, b) => Date.parse(since(a)) - Date.parse(since(b)));
  return [...inOrder("NeedsYou"), ...inOrder("Failed")];
}

function lastActivity({ openedAt }: RecentProject, sessions: Session[], now: number) {
  const ended = sessions.filter(({ mergedAt }) => !mergedAt).length;
  if (ended > 0) return text.endedSessions(ended);
  const merges = sessions.flatMap(({ mergedAt }) => mergedAt ?? []);
  const last = merges.sort((a, b) => Date.parse(a) - Date.parse(b)).at(-1);
  return last ? text.lastMerge(formatMoment(last)) : openedSentence(openedAt, now);
}
