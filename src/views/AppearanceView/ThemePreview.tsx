import type { CSSProperties } from "react";
import { sessionVariables, themeVariables, type Theme } from "../../theme/themes";
import styles from "./ThemePreview.module.css";

const TRUNK_Y = 107;
const NOW_X = 172;
const CURVE = 12;

/** `working` has where each thick part starts and ends. */
const LANES = [
  { startX: 22, y: 24, working: [[37, 88], [95, 142]] },
  { startX: 58, y: 51, working: [[74, 116], [123, NOW_X]] },
  { startX: 98, y: 78, working: [[113, NOW_X]] },
];

/** A small timeline, in the colors of the theme and not in the ones of the app. */
export function ThemePreview({ theme }: { theme: Theme }) {
  return (
    <div className={styles.preview} style={themeVariables(theme)}>
      <svg
        className={styles.drawing}
        viewBox="0 0 238 126"
        preserveAspectRatio="xMidYMid slice"
        aria-hidden
      >
        <path className={styles.now} d={`M${NOW_X} 0V126`} />
        <path className={styles.trunk} d={`M0 ${TRUNK_Y}H${NOW_X}`} />
        {LANES.map(({ startX, y, working }, index) => (
          <g
            key={y}
            style={
              theme.lineColors === "perSession"
                ? (sessionVariables(theme, index) as CSSProperties)
                : undefined
            }
          >
            <path
              className={styles.line}
              d={`M${startX} ${TRUNK_Y}V${y + CURVE}Q${startX} ${y} ${startX + CURVE} ${y}H${NOW_X}`}
            />
            {working.map(([from, to]) => (
              // The round ends go past the points by half the thickness.
              <path key={from} className={styles.working} d={`M${from + 3} ${y}H${to - 3}`} />
            ))}
            <circle className={styles.dot} cx={startX} cy={TRUNK_Y} r="4" />
            <circle className={styles.dot} cx={NOW_X} cy={y} r="5.5" />
          </g>
        ))}
        <rect className={styles.panel} x="186" y="39" width="40" height="48" rx="5" />
        <path className={styles.title} d="M193 51H217" />
        <path className={styles.detail} d="M193 60H210" />
        <rect className={styles.button} x="204" y="69" width="16" height="10" rx="3" />
      </svg>
    </div>
  );
}
