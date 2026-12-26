import type { CSSProperties } from "react";
import { text } from "../../i18n";
import { contrast, READABLE } from "../../theme/color";
import { SESSION_COLORS, type Theme } from "../../theme/themes";
import styles from "./ContrastChecks.module.css";
import { formatRatio } from "./draft";

interface Check {
  name: keyof typeof text.contrastChecks;
  color: string;
  under: string;
}

/** Whether the texts and the lines of the theme stand out from what is behind them. */
export function ContrastChecks({ theme }: { theme: Theme }) {
  const { background, surface, text: foreground, textMuted, added, addedBackground } = theme.colors;
  const checks: Check[] = [
    { name: "text", color: foreground, under: background },
    { name: "textMuted", color: textMuted, under: surface },
    { name: "added", color: added, under: addedBackground },
    { name: "line", color: weakestLine(theme), under: background },
  ];

  return (
    <section aria-labelledby="contrast-title">
      <header className={styles.header}>
        <h2 id="contrast-title" className={styles.title}>
          {text.canYouRead}
        </h2>
        <p className={styles.hint}>{text.contrastHint}</p>
      </header>
      <ul className={styles.checks}>
        {checks.map(({ name, color, under }) => {
          const ratio = contrast(color, under);
          const isHard = ratio < READABLE;
          return (
            <li
              key={name}
              className={styles.check}
              data-hard={isHard || undefined}
              style={{ background: under, "--sample": color, "--ink": inkOn(under) } as CSSProperties}
            >
              <span className={styles.top}>
                <Sample name={name} />
                <span className={styles.ratio}>{formatRatio(ratio)}</span>
              </span>
              <span className={styles.label}>{text.contrastChecks[name]}</span>
              <span className={styles.warning} role="status">
                {isHard && (
                  <>
                    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
                      <path d="M6 1.2l5 9.3H1zM6 4.8v2.6M6 9v.1" />
                    </svg>
                    {text.hardToRead}
                  </>
                )}
              </span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

function Sample({ name }: { name: Check["name"] }) {
  switch (name) {
    case "added":
      return (
        <code className={styles.code} aria-hidden>
          + total
        </code>
      );
    case "line":
      return (
        <svg className={styles.line} width="76" height="12" viewBox="0 0 76 12" aria-hidden>
          <path d="M44 6h24" />
          <path strokeWidth="6" d="M3 6h38" />
          <circle cx="69" cy="6" r="6" />
        </svg>
      );
    default:
      return (
        <span className={styles.letters} aria-hidden>
          Aa
        </span>
      );
  }
}

/** With a color per session, the hardest one to see. */
function weakestLine({ lineColors, colors }: Theme) {
  if (lineColors === "single") return colors.line;
  const ratio = (color: string) => contrast(color, colors.background);
  return SESSION_COLORS.map((name) => colors[name]).reduce((weakest, color) =>
    ratio(color) < ratio(weakest) ? color : weakest,
  );
}

/** The warning has to be read when the colors of the theme cannot. */
function inkOn(color: string) {
  const isLight = contrast(color, "#000000") > contrast(color, "#ffffff");
  return isLight ? "#000000" : "#ffffff";
}
