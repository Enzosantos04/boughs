import type { Line } from "./layout";
import styles from "./lines.module.css";
import { LANE_SIZES, START_DOTS, type LineSize } from "./sizes";

interface LaneDrawingProps {
  lane: Line & { y: number };
  trunkY: number;
  /** Where the visible range starts. */
  left?: number;
  size: LineSize;
  /** Draws a larger end. */
  highlighted: boolean;
}

export function LaneDrawing({
  lane: { session, y, startX, endX, startVisible, working, statusX },
  trunkY,
  left = 0,
  size,
  highlighted,
}: LaneDrawingProps) {
  const { curve, dot, thickness } = LANE_SIZES[size];
  const radius = Math.min(curve, endX - startX);
  const curveEnd = startVisible ? startX + radius : left;
  const path = startVisible
    ? `M${startX} ${trunkY}V${y + radius}Q${startX} ${y} ${startX + radius} ${y}H${endX}`
    : `M${left} ${y}H${endX}`;
  const cross = dot * 0.4;

  return (
    <g data-status={session.status} data-merged={session.mergedAt ? true : undefined}>
      <path className={styles.line} d={path} />
      {session.status === "Failed" && (
        <path className={styles.failedLine} d={`M${Math.max(statusX, curveEnd)} ${y}H${endX}`} />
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
        <circle className={styles.dot} cx={startX} cy={trunkY} r={START_DOTS[size]} />
      )}
      <circle
        className={styles.end}
        cx={endX}
        cy={y}
        r={highlighted ? Math.min(10, dot * 1.5) : dot}
      />
      {session.status === "Failed" && (
        <path
          className={styles.cross}
          d={`M${endX - cross} ${y - cross}l${2 * cross} ${2 * cross}m0 ${-2 * cross}l${-2 * cross} ${2 * cross}`}
        />
      )}
    </g>
  );
}
