import type { CSSProperties } from "react";
import { sessionVariables, themeVariables, type Theme } from "../../theme/themes";
import styles from "./ThemePreview.module.css";

const TRUNK_Y = 92;
const NOW_X = 172;
const CURVE = 12;

/** `working` has where each thick part starts and ends. */
const LANES = [
  { startX: 22, y: 20, working: [[36, 82], [90, 132]] },
  { startX: 58, y: 42, working: [[72, 112], [120, NOW_X]] },
  { startX: 98, y: 64, working: [[112, NOW_X]] },
];

/** A small timeline, in the colors of the theme and not in the ones of the app. */
export function ThemePreview({ theme }: { theme: Theme }) {
  return (
    <div className={styles.preview} style={themeVariables(theme)}>
      <svg
        className={styles.drawing}
        viewBox="0 0 238 112"
        preserveAspectRatio="xMidYMid slice"
        aria-hidden
      >
        <path className={styles.now} d={`M${NOW_X} 0V112`} />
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
              <path key={from} className={styles.working} d={`M${from + 2.5} ${y}H${to - 2.5}`} />
            ))}
            <circle className={styles.dot} cx={startX} cy={TRUNK_Y} r="3.5" />
            <circle className={styles.dot} cx={NOW_X} cy={y} r="4.5" />
          </g>
        ))}
        <rect className={styles.panel} x="182" y="32" width="48" height="38" rx="4" />
        <path className={styles.title} d="M189 42H218" />
        <path className={styles.detail} d="M189 50H212" />
        <rect className={styles.button} x="206" y="57" width="18" height="8" rx="2" />
      </svg>
    </div>
  );
}
