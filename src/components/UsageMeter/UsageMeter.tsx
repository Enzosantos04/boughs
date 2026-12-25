import { Fragment } from "react";
import type { Usage } from "../../api/usage";
import claudeIcon from "../../assets/claude.svg";
import codexIcon from "../../assets/codex.svg";
import { formatLimit, formatMoment, formatRemaining } from "../../format";
import { useNow } from "../../hooks/useNow";
import { useUsage } from "../../hooks/useUsage";
import { text } from "../../i18n";
import { UsageBar } from "./UsageBar";
import styles from "./UsageMeter.module.css";

/** How much of the user's plans was used, and how long until they reset. */
export function UsageMeter() {
  const now = useNow();
  const { claude, isClaudePending, codex } = useUsage(now);

  return (
    <div className={styles.meter}>
      {claude.length === 0 && !isClaudePending && (
        <span className={styles.agent} title={text.usagePlans}>
          <img className={styles.icon} src={claudeIcon} alt="Claude Code" />
          {text.usageLater}
        </span>
      )}
      {(claude.length > 0 || codex.length > 0) && <span>{text.used}</span>}
      {claude.length > 0 && <Agent name="Claude Code" icon={claudeIcon} limits={claude} now={now} />}
      {codex.length > 0 && <Agent name="Codex" icon={codexIcon} limits={codex} now={now} />}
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
      <UsageBar width={32} thickness={5} percent={limits[0].usedPercent} />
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
