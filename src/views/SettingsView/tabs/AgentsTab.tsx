import type { ReactNode } from "react";
import type { Program } from "../../../api/programs";
import { ClaudeIcon, CodexIcon } from "../../../components/BrandIcon/BrandIcon";
import { Button } from "../../../components/Button/Button";
import { InstallClaude } from "../../../components/InstallClaude/InstallClaude";
import { SettingIcon } from "../../../components/SettingIcon/SettingIcon";
import { Found, Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { errorMessage } from "../../../format";
import { useNow } from "../../../hooks/useNow";
import { useClaudeAccount, usePrograms } from "../../../hooks/usePrograms";
import { useUsage } from "../../../hooks/useUsage";
import { text } from "../../../i18n";
import styles from "./AgentsTab.module.css";

export function AgentsTab({ onOpenUsage }: { onOpenUsage: () => void }) {
  const { data: programs } = usePrograms();
  return (
    <SettingsPage title={text.settingsTabs.agents}>
      <Section title="Claude Code">
        <ProgramRow icon={<ClaudeIcon />} label={text.program} program={programs?.claude} />
        <InstallClaude className={styles.install} error={programs?.claude.error} />
        {programs?.claude.path && <AccountRow />}
      </Section>
      <Section title="Codex">
        <CodexRow onOpenUsage={onOpenUsage} />
      </Section>
      <Section title={text.tools}>
        <ProgramRow
          icon={<SettingIcon name="worktrees" />}
          label="Git"
          program={programs?.git}
        />
      </Section>
    </SettingsPage>
  );
}

function ProgramRow({
  icon,
  label,
  program,
}: {
  icon: ReactNode;
  label: string;
  /** Missing while it is being checked. */
  program: Program | undefined;
}) {
  const error = program?.error;
  return (
    <Row
      icon={icon}
      label={label}
      hint={error ? errorMessage(error) : (program?.path ?? null)}
      isPath={!error}
      failed={!!error}
    >
      {program && !error && <Found>{program.version ?? text.programFound}</Found>}
    </Row>
  );
}

function AccountRow() {
  const { signedIn, error, isWaiting, signIn } = useClaudeAccount();
  const hint = isWaiting ? text.finishInBrowser : text.claudeAccountHint;
  return (
    <Row
      icon={<SettingIcon name="account" />}
      label={text.claudeAccount}
      hint={error ? errorMessage(error) : hint}
      failed={error !== null}
    >
      {signedIn && <Found>{text.signedIn}</Found>}
      {signedIn === false && <Button onClick={signIn}>{text.signIn}</Button>}
    </Row>
  );
}

/** Without usage, such as when Codex is not installed, there is nothing to open. */
function CodexRow({ onOpenUsage }: { onOpenUsage: () => void }) {
  const { codex } = useUsage(useNow());
  const hasUsage = codex.length > 0;
  return (
    <Row
      icon={<CodexIcon />}
      label="Codex"
      hint={hasUsage ? text.codexHint : text.codexSessionsSoon}
    >
      {hasUsage && (
        <Button variant="quiet" className={styles.seeUsage} onClick={onOpenUsage}>
          {text.seeUsage}
          <svg width="5" height="8" viewBox="0 0 5 8" aria-hidden>
            <path d="M1 1l3 3-3 3" />
          </svg>
        </Button>
      )}
    </Row>
  );
}
