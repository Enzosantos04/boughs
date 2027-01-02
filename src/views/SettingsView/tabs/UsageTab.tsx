import type { ReactNode } from "react";
import type { Usage } from "../../../api/usage";
import { ClaudeIcon, CodexIcon } from "../../../components/BrandIcon/BrandIcon";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { Switch } from "../../../components/Switch/Switch";
import { UsageBar } from "../../../components/UsageMeter/UsageBar";
import { formatLimit, formatRemaining } from "../../../format";
import { useNow } from "../../../hooks/useNow";
import { useChangeSettings } from "../../../hooks/useSettings";
import { useSize } from "../../../hooks/useSize";
import { useUsage } from "../../../hooks/useUsage";
import { text } from "../../../i18n";
import { SessionsSection } from "./SessionsSection";
import { TokensSection } from "./TokensSection";
import styles from "./UsageTab.module.css";

export function UsageTab() {
  const { settings, change, error } = useChangeSettings();
  const now = useNow();
  const { claude, isClaudePending, codex } = useUsage(now);
  const hasClaude = claude.length > 0;
  const hasCodex = codex.length > 0;
  // Without the usage of Claude, its card already says which plans have it.
  const note = hasClaude ? `${text.usageMark} ${text.usagePlans}` : text.usageMark;

  return (
    <SettingsPage title={text.settingsTabs.usage} error={error}>
      <TokensSection now={now} />
      <SessionsSection />
      {!isClaudePending && (
        <Section
          title={text.limitsOf("Claude Code")}
          icon={<ClaudeIcon className={styles.icon} />}
          note={hasClaude && !hasCodex && note}
        >
          {hasClaude ? (
            <Limits limits={claude} now={now} />
          ) : (
            <Row label={text.usageLater} hint={text.usagePlans} />
          )}
        </Section>
      )}
      {hasCodex && (
        <Section
          title={text.limitsOf("Codex")}
          icon={<CodexIcon className={styles.icon} />}
          aside={text.codexSessionsSoon}
          note={note}
        >
          <Limits limits={codex} now={now} />
        </Section>
      )}
      <Section title={text.options}>
        <Row label={text.notifyHighUsage}>
          <Switch
            label={text.notifyHighUsage}
            checked={settings.notifyUsage}
            onChange={(notifyUsage) => change({ notifyUsage })}
          />
        </Row>
        <Row label={text.showUsage} hint={text.showUsageHint}>
          <Switch
            label={text.showUsage}
            checked={settings.showUsage}
            onChange={(showUsage) => change({ showUsage })}
          />
        </Row>
      </Section>
    </SettingsPage>
  );
}

function Limits({ limits, now }: { limits: Usage[]; now: number }): ReactNode {
  return limits.map(({ minutes, usedPercent, resetsAt }) => (
    <div key={minutes} className={styles.limit}>
      <div className={styles.words}>
        <span className={styles.name}>{formatLimit(minutes)}</span>
        <span className={styles.resets}>
          {text.resetsIn(formatRemaining(Date.parse(resetsAt) - now))}
        </span>
        <span className={styles.percent}>{Math.round(usedPercent)}%</span>
      </div>
      <Bar percent={usedPercent} />
    </div>
  ));
}

/** As wide as the card, with a mark where the usage gets high. */
function Bar({ percent }: { percent: number }) {
  const [ref, size] = useSize<HTMLDivElement>();
  return (
    <div ref={ref} className={styles.bar}>
      {size && <UsageBar width={size.width} thickness={7} percent={percent} />}
    </div>
  );
}
