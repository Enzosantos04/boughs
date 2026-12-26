import { useIsNew } from "../../hooks/useIsNew";
import type { Loop } from "./layout";
import styles from "./lines.module.css";
import { LOOP_SIZES, START_DOTS, type LineSize } from "./sizes";

export function LoopDrawing({
  loop: { session, y, startX, endX, startVisible, working },
  trunkY,
  left = 0,
  size,
}: {
  loop: Loop;
  trunkY: number;
  /** Where the visible range starts. */
  left?: number;
  size: LineSize;
}) {
  const isNew = useIsNew(session.mergedAt);
  const { curve, dot, thickness } = LOOP_SIZES[size];
  const radius = Math.min(curve, (endX - startX) / 2);
  const from = startVisible ? startX + radius : left;
  const to = endX - radius;
  const start = startVisible
    ? `M${startX} ${trunkY}V${y - radius}Q${startX} ${y} ${from} ${y}`
    : `M${left} ${y}`;
  return (
    <g className={styles.loop} data-new={isNew || undefined}>
      <path
        className={styles.line}
        d={`${start}H${to}Q${endX} ${y} ${endX} ${y - radius}V${trunkY}`}
        pathLength={1}
      />
      {working.map((part, index) => {
        const partStart = Math.max(part.from, from) + thickness / 2;
        const partEnd = Math.min(part.to, to) - thickness / 2;
        if (partEnd <= partStart) return null;
        return (
          <path
            key={index}
            className={styles.working}
            strokeWidth={thickness}
            d={`M${partStart} ${y}H${partEnd}`}
          />
        );
      })}
      {startVisible && <circle className={styles.loopStart} cx={startX} cy={trunkY} r={START_DOTS[size]} />}
      <circle className={styles.end} cx={endX} cy={trunkY} r={dot} />
    </g>
  );
}
