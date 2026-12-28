import { useEffect, useEffectEvent, useState, type ReactNode } from "react";
import type { Program } from "../../api/programs";
import type { FinishedNotices, Language, Settings, TimelineRange } from "../../api/settings";
import type { Usage } from "../../api/usage";
import claudeIcon from "../../assets/claude.svg";
import codexIcon from "../../assets/codex.svg";
import logo from "../../assets/logo.svg";
import { Button } from "../../components/Button/Button";
import { Footer } from "../../components/Footer/Footer";
import { InstallClaude } from "../../components/InstallClaude/InstallClaude";
import { Segmented } from "../../components/Segmented/Segmented";
import { Switch } from "../../components/Switch/Switch";
import { UsageBar } from "../../components/UsageMeter/UsageBar";
import { WorktreesDialog } from "../../components/WorktreesDialog/WorktreesDialog";
import { errorMessage, formatLimit, formatRemaining, formatSize } from "../../format";
import { useNow } from "../../hooks/useNow";
import { useAppVersion, useClaudeAccount, usePrograms } from "../../hooks/usePrograms";
import { useSaveSettings, useSettings } from "../../hooks/useSettings";
import { useUsage } from "../../hooks/useUsage";
import {
  useOpenWorktreeFolder,
  useWorktreeFolder,
  useWorktrees,
} from "../../hooks/useWorktrees";
import { text } from "../../i18n";
import { hasOverlayTitleBar, shortcutLabels } from "../../platform";
import styles from "./SettingsView.module.css";

/** Each one in its own language, for whoever does not read the current one. */
const LANGUAGES: { value: Language; label: string }[] = [
  { value: "english", label: "English" },
  { value: "portuguese", label: "Português" },
];
const FINISHED_NOTICES: FinishedNotices[] = ["never", "allDone", "eachSubagent"];
const RANGES: TimelineRange[] = ["twoHours", "eightHours", "oneDay"];
const LEVELS = ["1", "2", "3", "4"];

export function SettingsView({ onClose }: { onClose: () => void }) {
  const settings = useSettings();
  const saveSettings = useSaveSettings();
  const { data: version } = useAppVersion();
  const change = (changes: Partial<Settings>) => saveSettings.mutate({ ...settings, ...changes });
  const toggle = (name: "notifyNeedsYou" | "notifyUsage" | "showUsage") => (
    <Row label={text[name]}>
      <Switch
        label={text[name]}
        checked={settings[name]}
        onChange={(checked) => change({ [name]: checked })}
      />
    </Row>
  );

  const closeWithEscape = useEffectEvent((event: KeyboardEvent) => {
    // In a dialog, it closes only the dialog.
    if (event.key !== "Escape" || document.querySelector("dialog[open]")) return;
    // Or it would also close the dialog that comes back with the other screen.
    event.preventDefault();
    onClose();
  });
  useEffect(() => {
    const listener = (event: KeyboardEvent) => closeWithEscape(event);
    window.addEventListener("keydown", listener);
    return () => window.removeEventListener("keydown", listener);
  }, []);

  return (
    <div className={styles.view}>
      <header
        className={styles.bar}
        data-overlay={hasOverlayTitleBar || undefined}
        data-tauri-drag-region
      >
        <button
          type="button"
          className={styles.back}
          aria-label={text.back}
          onClick={onClose}
        >
          <svg width="8" height="12" viewBox="0 0 8 12" aria-hidden>
            <path d="M6.5 1l-5 5 5 5" />
          </svg>
        </button>
        <h1 className={styles.title}>{text.settings}</h1>
        <span className={styles.close}>{text.escToClose}</span>
      </header>
      <main className={styles.main}>
        {saveSettings.error && (
          <p role="alert" className={styles.error}>
            {errorMessage(saveSettings.error)}
          </p>
        )}
        <UsageSection />
        <div className={styles.columns}>
          <div className={styles.column}>
            <ProgramsSection />
            <WorktreesSection />
            <Section title={text.language}>
              <Row label={text.appLanguage}>
                <Segmented
                  label={text.appLanguage}
                  options={LANGUAGES}
                  value={settings.language}
                  onChange={(language) => change({ language })}
                />
              </Row>
            </Section>
          </div>
          <div className={styles.column}>
            <Section title={text.sessions}>
              <Row label={text.orchestration} hint={text.orchestrationHint}>
                <Switch
                  label={text.orchestration}
                  checked={settings.orchestration}
                  onChange={(orchestration) => change({ orchestration })}
                />
              </Row>
              {settings.orchestration && (
                <Row label={text.orchestrationLevels} hint={text.orchestrationLevelsHint}>
                  <Segmented
                    label={text.orchestrationLevels}
                    options={LEVELS.map((value) => ({ value, label: value }))}
                    value={String(settings.orchestrationLevels)}
                    onChange={(value) => change({ orchestrationLevels: Number(value) })}
                  />
                </Row>
              )}
            </Section>
            <Section title={text.notifications}>
              {toggle("notifyNeedsYou")}
              <Row label={text.finishedNotices} hint={text.finishedNoticesHint} isHintBelow>
                <Segmented
                  label={text.finishedNotices}
                  options={FINISHED_NOTICES.map((value) => ({
                    value,
                    label: text.finishedNoticesOptions[value],
                  }))}
                  value={settings.finishedNotices}
                  onChange={(finishedNotices) => change({ finishedNotices })}
                />
              </Row>
              {toggle("notifyUsage")}
            </Section>
            <Section title={text.timeline}>
              <Row label={text.visibleRange}>
                <Segmented
                  label={text.visibleRange}
                  options={RANGES.map((value) => ({ value, label: text.ranges[value] }))}
                  value={settings.timelineRange}
                  onChange={(timelineRange) => change({ timelineRange })}
                />
              </Row>
              {toggle("showUsage")}
            </Section>
            <Section title={text.shortcuts}>
              <Row label={text.newSession}>
                <kbd className={styles.shortcut}>{shortcutLabels.newSession}</kbd>
              </Row>
              <Row label={text.collapseSession}>
                <kbd className={styles.shortcut}>{shortcutLabels.up}</kbd>
              </Row>
              <Row label={text.settings}>
                <kbd className={styles.shortcut}>{shortcutLabels.settings}</kbd>
              </Row>
            </Section>
          </div>
        </div>
      </main>
      <Footer>
        {version && (
          <span className={styles.version}>
            <img className={styles.logo} src={logo} alt="" />
            {text.appVersion(version)}
          </span>
        )}
      </Footer>
    </div>
  );
}

function UsageSection() {
  const now = useNow();
  const { claude, isClaudePending, codex } = useUsage(now);
  return (
    <section className={styles.usage}>
      <h2 className={styles.heading}>{text.usage}</h2>
      <div className={styles.columns}>
        <AgentUsage name="Claude Code" icon={claudeIcon} limits={claude} now={now}>
          {claude.length === 0 && !isClaudePending && (
            <p className={styles.hint}>
              {text.usageLater}. {text.usagePlans}
            </p>
          )}
        </AgentUsage>
        {codex.length > 0 && (
          <AgentUsage
            name="Codex"
            icon={codexIcon}
            note={text.codexSessionsSoon}
            limits={codex}
            now={now}
          />
        )}
      </div>
    </section>
  );
}

function AgentUsage({
  name,
  icon,
  note,
  limits,
  now,
  children,
}: {
  name: string;
  icon: string;
  note?: string;
  limits: Usage[];
  now: number;
  children?: ReactNode;
}) {
  return (
    <div>
      <h3 className={styles.agent}>
        <img className={styles.icon} src={icon} alt="" />
        {name}
        {note && <span className={styles.note}>{note}</span>}
      </h3>
      {limits.map(({ minutes, usedPercent, resetsAt }) => (
        <div key={minutes} className={styles.limit}>
          <span>{formatLimit(minutes)}</span>
          <UsageBar width={200} thickness={9} percent={usedPercent} />
          <span className={styles.percent}>{Math.round(usedPercent)}%</span>
          <span className={styles.resets}>
            {text.resetsIn(formatRemaining(Date.parse(resetsAt) - now))}
          </span>
        </div>
      ))}
      {children}
    </div>
  );
}

function ProgramsSection() {
  const { data: programs } = usePrograms();
  return (
    <Section title={text.programs}>
      {programs && <ProgramRow name="Claude Code" program={programs.claude} />}
      {programs && <ProgramRow name="Git" program={programs.git} />}
      {programs?.claude.path && <AccountRow />}
    </Section>
  );
}

function ProgramRow({
  name,
  program: { path, version, error },
}: {
  name: string;
  program: Program;
}) {
  return (
    <>
      <Row label={name} hint={error ? errorMessage(error) : path} isPath={!error} failed={!!error}>
        {!error && <Found>{version ?? text.programFound}</Found>}
      </Row>
      <InstallClaude className={styles.install} error={error} />
    </>
  );
}

function AccountRow() {
  const { signedIn, error, isWaiting, signIn } = useClaudeAccount();
  const hint = isWaiting ? text.finishInBrowser : text.claudeAccountHint;
  return (
    <Row
      label={text.claudeAccount}
      hint={error ? errorMessage(error) : hint}
      failed={error !== null}
    >
      {signedIn && <Found>{text.signedIn}</Found>}
      {signedIn === false && <Button onClick={signIn}>{text.signIn}</Button>}
    </Row>
  );
}

function WorktreesSection() {
  const { data: folder } = useWorktreeFolder();
  const openFolder = useOpenWorktreeFolder();
  const { data: worktrees, error } = useWorktrees();
  const [choosing, setChoosing] = useState(false);
  const size = worktrees?.reduce((total, worktree) => total + worktree.size, 0) ?? 0;

  function summary() {
    if (error) return errorMessage(error);
    if (!worktrees) return text.measuring;
    if (worktrees.length === 0) return text.noWorktrees;
    return text.diskSpaceHint(worktrees.length, formatSize(size));
  }

  return (
    <Section title={text.worktrees}>
      <Row
        label={text.folder}
        hint={openFolder.error ? errorMessage(openFolder.error) : folder}
        isPath={!openFolder.error}
        failed={openFolder.error !== null}
      >
        <Button onClick={() => openFolder.mutate()}>{text.open}</Button>
      </Row>
      <Row label={text.diskSpace} hint={summary()} failed={error !== null}>
        <Button disabled={!worktrees?.length} onClick={() => setChoosing(true)}>
          {text.choose}
        </Button>
      </Row>
      {choosing && worktrees && (
        <WorktreesDialog worktrees={worktrees} onClose={() => setChoosing(false)} />
      )}
    </Section>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h2 className={styles.heading}>{title}</h2>
      {children}
    </section>
  );
}

function Row({
  label,
  hint,
  isHintBelow = false,
  isPath = false,
  failed = false,
  children,
}: {
  label: string;
  hint?: string | null;
  /** Under the control too, with the whole width. */
  isHintBelow?: boolean;
  isPath?: boolean;
  failed?: boolean;
  children?: ReactNode;
}) {
  const details = hint !== undefined && (
    <p
      className={styles.hint}
      data-path={isPath || undefined}
      data-failed={failed || undefined}
      title={isPath ? (hint ?? undefined) : undefined}
    >
      {hint}
    </p>
  );
  return (
    <div
      className={styles.row}
      data-hint={hint !== undefined || undefined}
      data-hint-below={isHintBelow || undefined}
    >
      <div className={styles.label}>
        {label}
        {!isHintBelow && details}
      </div>
      {children}
      {isHintBelow && details}
    </div>
  );
}

function Found({ children }: { children: ReactNode }) {
  return (
    <span className={styles.found}>
      <svg width="11" height="11" viewBox="0 0 11 11" aria-hidden>
        <path d="M1 6l3 3 6-7" />
      </svg>
      {children}
    </span>
  );
}
