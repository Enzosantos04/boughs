import type { useSessionColors } from "../../hooks/useSessionColors";
import { LineEnd } from "./LaneDrawing";
import { TREE_INDENT, type Lane } from "./layout";
import styles from "./lines.module.css";

const CURVE = 12;
const RADIUS = 6;

/**
 * With a session open, only the ends of the lines are left. This draws again who
 * started each session, between the end of its line and the names.
 */
export function GroupTree({
  lanes,
  nowX,
  openId,
  helpers,
  colorOf,
}: {
  lanes: Lane[];
  nowX: number;
  openId: string | null;
  /** How many sessions that one started are at work. */
  helpers: (id: string) => number;
  colorOf: ReturnType<typeof useSessionColors>;
}) {
  const inGroup = lanes.filter(({ depth }) => depth > 0);
  return (
    <>
      {/* All of them first, so that no line goes over an end. */}
      {inGroup.map(({ session, depth, y, originY }) => {
        const x = nowX + depth * TREE_INDENT;
        const stemX = x - TREE_INDENT;
        return (
          <path
            key={session.id}
            className={styles.line}
            style={colorOf(session)}
            d={`M${stemX} ${originY}V${y - CURVE}Q${stemX} ${y} ${stemX + CURVE} ${y}H${x}`}
          />
        );
      })}
      {inGroup.map(({ session, depth, y }) => {
        const { id, status, mergedAt } = session;
        const waiting = status === "Done" && helpers(id) > 0;
        return (
          <g
            key={id}
            style={colorOf(session)}
            data-status={status}
            data-merged={mergedAt ? true : undefined}
            data-waiting={waiting || undefined}
          >
            <LineEnd
              status={status}
              waiting={waiting}
              x={nowX + depth * TREE_INDENT}
              y={y}
              radius={id === openId ? RADIUS * 1.4 : RADIUS}
            />
          </g>
        );
      })}
    </>
  );
}
