import { useSize } from "../../../hooks/useSize";
import { text } from "../../../i18n";
import styles from "./OrchestrationLevels.module.css";

const PITCH = 26;
/** From the edges to the first and the last line, for their texts. */
const MARGIN = 10;
/** At the right of the lines. */
const NAMES_WIDTH = 110;
const CURVE = 10;
const THICKNESS = 5;
/** Where the first session starts, and from there to the next ones, in parts of the lines. */
const FIRST_START = 0.06;
const STEP = 0.18;

/** A stair with the session of the user and, above it, each level that others can start. */
export function OrchestrationLevels({ levels, max }: { levels: number; max: number }) {
  const [ref, size] = useSize<HTMLDivElement>();
  const names = [text.yourSession, ...Array.from({ length: max }, (_, i) => text.level(i + 1))];
  const allowed = names.slice(0, levels + 1);
  const height = (max + 1) * PITCH + 2 * MARGIN;
  const yOf = (level: number) => height - MARGIN - (level + 1) * PITCH;

  return (
    <div className={styles.stage}>
      <div
        ref={ref}
        className={styles.drawing}
        style={{ height }}
        role="img"
        aria-label={`${text.levelsDrawing}: ${allowed.join(", ")}`}
      >
        {size && (
          <Lines
            width={size.width}
            height={height}
            count={names.length}
            levels={levels}
            yOf={yOf}
          />
        )}
        <span className={styles.name} data-trunk style={{ top: yOf(-1) }}>
          main
        </span>
        {names.map((name, level) => (
          <span
            key={name}
            className={styles.name}
            data-off={level > levels || undefined}
            style={{ top: yOf(level) }}
          >
            {name}
          </span>
        ))}
      </div>
    </div>
  );
}

function Lines({
  width,
  height,
  count,
  levels,
  yOf,
}: {
  width: number;
  height: number;
  count: number;
  levels: number;
  yOf: (level: number) => number;
}) {
  const end = width - NAMES_WIDTH;
  const startOf = (level: number) => Math.round(end * (FIRST_START + level * STEP));
  /** Each session goes back to work after the ones above it. */
  const resumeOf = (level: number) => {
    const last = startOf(levels);
    return last + ((levels - level + 1) / (levels + 2)) * (end - last);
  };

  return (
    <svg className={styles.lines} width={width} height={height}>
      <path className={styles.trunk} d={`M1.5 ${yOf(-1)}H${end}`} />
      {Array.from({ length: count }, (_, level) => {
        const x = startOf(level);
        const y = yOf(level);
        const isOff = level > levels;
        // Leaves a gap, because there is nothing to start it.
        const from = yOf(level - 1) - (isOff ? 4 : 0);
        const line = `M${x} ${from}V${y + CURVE}Q${x} ${y} ${x + CURVE} ${y}`;
        if (isOff) {
          return (
            <g key={level} className={styles.off}>
              <path d={`${line}H${end - 4}`} />
              <circle cx={end} cy={y} r={4} />
            </g>
          );
        }
        // The round ends go past the points by half the thickness.
        const work = x + CURVE + THICKNESS / 2;
        return (
          <g key={level}>
            <path className={styles.line} d={`${line}H${end}`} />
            <path
              className={styles.working}
              strokeWidth={THICKNESS}
              d={
                level === levels
                  ? `M${work} ${y}H${end}`
                  : `M${work} ${y}H${startOf(level + 1)}M${resumeOf(level)} ${y}H${end}`
              }
            />
            <circle className={styles.dot} cx={x} cy={from} r={4} />
            <circle className={styles.dot} cx={end} cy={y} r={5} />
          </g>
        );
      })}
    </svg>
  );
}
