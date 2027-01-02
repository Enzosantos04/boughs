import type { Session, SessionStatus } from "../../../api/sessions";
import { LaneDrawing } from "../../../components/Timeline/LaneDrawing";
import { createScale, placeLines, placeLoops } from "../../../components/Timeline/layout";
import { LoopDrawing } from "../../../components/Timeline/LoopDrawing";
import { formatTime } from "../../../format";
import { useSessionColors } from "../../../hooks/useSessionColors";
import { useSettings } from "../../../hooks/useSettings";
import { useSize } from "../../../hooks/useSize";
import { text } from "../../../i18n";
import styles from "./TimelinePreview.module.css";

const MINUTE = 60_000;
/** Any day at 01:55. Only the times are shown. */
const NOW = new Date(2026, 0, 2, 1, 55).getTime();
/** To the right of "Now". */
const MARGIN = 98;

const FIRST_Y = 56;
const PITCH = 34;
const TRUNK_Y = 160;
const LOOP_Y = 177;

/** Oldest first. Each one has how many minutes ago it started, and when it worked. */
const OPEN = [
  session(0, 104, [[101, 83], [81, 56], [54, 29]]),
  session(1, 68, [[65, 48], [46, 0]]),
  session(2, 29, [[26, 0]]),
];
/** They only show in the longer ranges. */
const MERGED = [
  session(3, 1300, [[1270, 1180], [1150, 1070]], 1040),
  session(4, 940, [[920, 720]], 680),
  session(5, 450, [[436, 400], [390, 360]], 345),
  session(6, 305, [[292, 240]], 225),
];

/** Made-up sessions, in the range and with the lines that the user chose. */
export function TimelinePreview() {
  const [ref, size] = useSize<HTMLDivElement>();
  return (
    <div
      ref={ref}
      className={styles.preview}
      role="img"
      aria-label={text.timelineExample}
    >
      {size && <Drawing {...size} />}
    </div>
  );
}

function Drawing({ width, height }: { width: number; height: number }) {
  const { timelineRange: range } = useSettings();
  const colorOf = useSessionColors();
  const nowX = width - MARGIN;
  const scale = createScale({ range, now: NOW, left: 0, nowX });

  return (
    <>
      <svg className={styles.drawing} width={width} height={height}>
        {scale.ticks.map(({ x, time }) => (
          <line key={time} className={styles.grid} x1={x} x2={x} y1={0} y2={height} />
        ))}
        <line className={styles.nowLine} x1={nowX} x2={nowX} y1={0} y2={height} />
        <path className={styles.trunk} d={`M0 ${TRUNK_Y}H${nowX}`} />
        {placeLoops(MERGED, scale).map((loop) => (
          <LoopDrawing
            key={loop.session.id}
            loop={{ ...loop, y: LOOP_Y }}
            trunkY={TRUNK_Y}
            size="mini"
          />
        ))}
        {placeLines(OPEN, scale, "mini").map((line, index) => (
          <g key={line.session.id} style={colorOf(line.session)}>
            <LaneDrawing
              lane={{ ...line, y: FIRST_Y + index * PITCH }}
              originY={TRUNK_Y}
              size="mini"
              highlighted={false}
            />
          </g>
        ))}
      </svg>
      {scale.ticks.map(({ x, time }) => (
        <span key={time} className={styles.time} style={{ left: x + 6 }}>
          {formatTime(time)}
        </span>
      ))}
      <span className={styles.time} data-now style={{ left: nowX + 8 }}>
        {text.now(formatTime(NOW))}
      </span>
    </>
  );
}

/** `place` is the order in which they started. */
function session(
  place: number,
  createdAt: number,
  working: [from: number, to: number][],
  mergedAt?: number,
): Session {
  const at = (minutesAgo: number) => new Date(NOW - minutesAgo * MINUTE).toISOString();
  const merged = mergedAt === undefined ? null : at(mergedAt);
  const change = (status: SessionStatus, minutesAgo: number) => ({ status, at: at(minutesAgo) });
  return {
    id: String(place),
    agent: { kind: "claude", name: "Claude Code", supported: true },
    prompt: null,
    repoPath: "",
    worktree: null,
    // None is at work right now, or its end would keep turning next to the options.
    status: "Done",
    createdAt: at(createdAt),
    endedAt: merged,
    mergedAt: merged,
    changes: working.flatMap(([from, to]) => [change("Working", from), change("Done", to)]),
    activity: null,
    failure: null,
    parentId: null,
    subagents: [],
    awaitingTerminal: false,
    place,
  };
}
