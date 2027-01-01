import type { SessionStatus } from "../../api/sessions";
import type { LineWidth } from "../../api/settings";
import { useIsNew } from "../../hooks/useIsNew";
import { useSettings } from "../../hooks/useSettings";
import type { Line } from "./layout";
import styles from "./lines.module.css";
import { IDLE_THICKNESS, LANE_SIZES, LINE_SCALES, START_DOTS, type LineSize } from "./sizes";

interface LaneDrawingProps {
  lane: Line & { y: number };
  /** The line it leaves: the trunk or the one of another session. */
  originY: number;
  /** Where the visible range starts. */
  left?: number;
  size: LineSize;
  /** Draws a larger end. */
  highlighted: boolean;
  /** Its turn is over, but it goes on when the sessions that it started finish. */
  waiting?: boolean;
  /** Others leave its line. */
  leading?: boolean;
  /** The choice of the user, if it is not set. */
  lineWidth?: LineWidth;
}

export function LaneDrawing({
  lane: { session, y, startX, endX, startVisible, working, statusX },
  originY,
  left = 0,
  size,
  highlighted,
  waiting = false,
  leading = false,
  lineWidth,
}: LaneDrawingProps) {
  const isNew = useIsNew(session.createdAt);
  const { appearance } = useSettings();
  const scale = LINE_SCALES[lineWidth ?? appearance.lineWidth];
  const { curve, dot } = LANE_SIZES[size];
  const thickness = LANE_SIZES[size].thickness * scale;
  const idleThickness = IDLE_THICKNESS * scale;
  const radius = Math.min(curve, endX - startX);
  const curveEnd = startVisible ? startX + radius : left;
  // The trunk is below, and the session that started this one, above.
  const bend = originY > y ? y + radius : y - radius;
  const path = startVisible
    ? `M${startX} ${originY}V${bend}Q${startX} ${y} ${startX + radius} ${y}H${endX}`
    : `M${left} ${y}H${endX}`;
  const { status } = session;
  const endRadius = highlighted ? Math.min(10, dot * 1.5) : dot;

  return (
    <g
      data-status={status}
      data-merged={session.mergedAt ? true : undefined}
      data-new={isNew || undefined}
      data-waiting={waiting || undefined}
      data-leading={leading || undefined}
    >
      {/* With a length of 1, so that the animation that draws it does not measure it. */}
      <path className={styles.line} strokeWidth={idleThickness} d={path} pathLength={1} />
      {status === "Failed" && (
        <path
          className={styles.failedLine}
          strokeWidth={idleThickness}
          d={`M${Math.max(statusX, curveEnd)} ${y}H${endX}`}
        />
      )}
      {working.map(({ from, to }, index) => {
        // The round ends go past the points by half the thickness.
        const start = Math.max(from, curveEnd) + thickness / 2;
        if (to <= curveEnd) return null;
        return (
          <path
            key={index}
            className={styles.working}
            strokeWidth={thickness}
            d={`M${start} ${y}H${Math.max(start + 0.01, to - thickness / 2)}`}
          />
        );
      })}
      {startVisible && (
        <circle className={styles.dot} cx={startX} cy={originY} r={START_DOTS[size]} />
      )}
      <LineEnd status={status} waiting={waiting} x={endX} y={y} radius={endRadius} />
    </g>
  );
}

/** Tells the status. Its colors come from the attributes of the element around it. */
export function LineEnd({
  status,
  waiting,
  x,
  y,
  radius,
}: {
  status: SessionStatus;
  waiting: boolean;
  x: number;
  y: number;
  radius: number;
}) {
  const cross = radius * 0.4;
  const isTurning = status === "Starting" || status === "Working" || waiting;
  return (
    <>
      {status === "NeedsYou" && <circle className={styles.call} cx={x} cy={y} r={radius} />}
      {isTurning ? (
        <Spinner x={x} y={y} radius={radius} />
      ) : (
        <circle className={styles.end} cx={x} cy={y} r={radius} />
      )}
      {status === "Failed" && (
        <path
          className={styles.cross}
          d={`M${x - cross} ${y - cross}l${2 * cross} ${2 * cross}m0 ${-2 * cross}l${-2 * cross} ${2 * cross}`}
        />
      )}
    </>
  );
}

/** The end of a line that is still growing. */
function Spinner({ x, y, radius }: { x: number; y: number; radius: number }) {
  return (
    <g className={styles.spinner}>
      {/* Keeps the lines behind it away from the ring. */}
      <circle className={styles.halo} cx={x} cy={y} r={radius + 3} />
      <circle className={styles.track} cx={x} cy={y} r={radius} />
      <circle className={styles.ring} cx={x} cy={y} r={radius} pathLength={100} />
      <circle className={styles.core} cx={x} cy={y} r={radius * 0.42} />
    </g>
  );
}
