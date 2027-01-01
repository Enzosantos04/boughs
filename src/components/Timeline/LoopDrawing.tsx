import type { LineWidth } from "../../api/settings";
import { useIsNew } from "../../hooks/useIsNew";
import { useSettings } from "../../hooks/useSettings";
import type { Loop } from "./layout";
import styles from "./lines.module.css";
import { IDLE_THICKNESS, LINE_SCALES, LOOP_SIZES, START_DOTS, type LineSize } from "./sizes";

export function LoopDrawing({
  loop: { session, y, startX, endX, startVisible, working },
  trunkY,
  left = 0,
  size,
  lineWidth,
}: {
  loop: Loop;
  trunkY: number;
  /** Where the visible range starts. */
  left?: number;
  size: LineSize;
  /** The choice of the user, if it is not set. */
  lineWidth?: LineWidth;
}) {
  const isNew = useIsNew(session.mergedAt);
  const { appearance } = useSettings();
  const scale = LINE_SCALES[lineWidth ?? appearance.lineWidth];
  const { curve, dot } = LOOP_SIZES[size];
  const thickness = LOOP_SIZES[size].thickness * scale;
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
        strokeWidth={IDLE_THICKNESS * scale}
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
