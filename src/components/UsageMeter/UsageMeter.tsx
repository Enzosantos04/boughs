import { Fragment } from "react";
import type { Usage } from "../../api/usage";
import claudeIcon from "../../assets/claude.svg";
import codexIcon from "../../assets/codex.svg";
import { formatLimit, formatMoment, formatRemaining } from "../../format";
import { useNow } from "../../hooks/useNow";
import { useClaudeUsage, useCodexUsage } from "../../hooks/useUsage";
import { text } from "../../i18n/en";
import styles from "./UsageMeter.module.css";

/** How much of the user's plans was used, and how long until they reset. */
export function UsageMeter() {
  const now = useNow();
  const claude = useClaudeUsage();
  const codex = useCodexUsage();
  // A limit that has reset says nothing until the next response.
  const current = (usage: Usage[] = []) =>
    usage.filter(({ resetsAt }) => Date.parse(resetsAt) > now);
  const claudeLimits = current(claude.data);
  // Signed out since the last answer, for example.
  const codexLimits = codex.isError ? [] : current(codex.data);

  return (
    <div className={styles.meter}>
      {claudeLimits.length === 0 && !claude.isPending && (
        <span className={styles.agent} title={text.usagePlans}>
          <img className={styles.icon} src={claudeIcon} alt="Claude Code" />
          {text.usageLater}
        </span>
      )}
      {(claudeLimits.length > 0 || codexLimits.length > 0) && <span>{text.used}</span>}
      {claudeLimits.length > 0 && (
        <Agent name="Claude Code" icon={claudeIcon} limits={claudeLimits} now={now} />
      )}
      {codexLimits.length > 0 && (
        <Agent name="Codex" icon={codexIcon} limits={codexLimits} now={now} />
      )}
    </div>
  );
}

function Agent({
  name,
  icon,
  limits,
  now,
}: {
  name: string;
  icon: string;
  limits: Usage[];
  now: number;
}) {
  return (
    <span className={styles.agent}>
      <img className={styles.icon} src={icon} alt={name} />
      <Bar percent={limits[0].usedPercent} />
      {limits.map(({ minutes, usedPercent, resetsAt, updatedAt }, index) => {
        const percent = Math.round(usedPercent);
        const remaining = formatRemaining(Date.parse(resetsAt) - now);
        return (
          <Fragment key={minutes}>
            {index > 0 && <span aria-hidden>·</span>}
            <span
              className={styles.limit}
              title={text.usageDetail({
                name,
                limit: formatLimit(minutes),
                percent,
                remaining,
                updatedAt: formatMoment(updatedAt),
              })}
            >
              <span className={styles.percent}>{percent}%</span>
              {remaining}
            </span>
          </Fragment>
        );
      })}
    </span>
  );
}

const WIDTH = 32;
const THICKNESS = 5;

/** The same drawing as the lines of the sessions: thin, and thick where it was used. */
function Bar({ percent }: { percent: number }) {
  const end = THICKNESS / 2 + (percent / 100) * (WIDTH - THICKNESS);
  return (
    <svg width={WIDTH} height={7} aria-hidden>
      <path className={styles.track} d={`M0 3.5H${WIDTH}`} />
      {percent > 0 && (
        <path
          className={styles.used}
          strokeWidth={THICKNESS}
          d={`M${THICKNESS / 2} 3.5H${Math.max(THICKNESS / 2 + 0.01, end)}`}
        />
      )}
    </svg>
  );
}
