import { useState } from "react";
import type { SessionStatus } from "../../api/sessions";
import { Button } from "../../components/Button/Button";
import { DiffPanel } from "../../components/DiffPanel/DiffPanel";
import { Footer } from "../../components/Footer/Footer";
import { Legend } from "../../components/Legend/Legend";
import { NewSessionDialog } from "../../components/NewSessionDialog/NewSessionDialog";
import { RemovedNotice } from "../../components/RemovedNotice/RemovedNotice";
import { SessionPanel } from "../../components/SessionPanel/SessionPanel";
import { Timeline } from "../../components/Timeline/Timeline";
import { ProjectMenu } from "../../components/TopBar/ProjectMenu";
import { TopBar } from "../../components/TopBar/TopBar";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { useProjectSelection } from "../../context/ProjectContext";
import { useLinger } from "../../hooks/useLinger";
import { useOpenProject } from "../../hooks/useOpenProject";
import { useProject } from "../../hooks/useProject";
import { useRemoveSession } from "../../hooks/useRemoveSession";
import { useRestoreSession } from "../../hooks/useRestoreSession";
import { useResumeSession } from "../../hooks/useResumeSession";
import { useSessionOnScreen } from "../../hooks/useSessionOnScreen";
import { useSessions } from "../../hooks/useSessions";
import { useShortcut } from "../../hooks/useShortcut";
import { errorMessage, sessionTitle } from "../../format";
import { text } from "../../i18n";
import { shortcutLabels } from "../../platform";
import styles from "./TimelineView.module.css";

/** Time for the view to move back to the timeline. */
const PANEL_EXIT_MS = 420;
/** With more sessions than this, the top bar sums them up. */
const SUMMARY_FROM = 6;
const SUMMARY: [SessionStatus, (count: number) => string][] = [
  ["NeedsYou", (count) => text.needsYouCount(count)],
  ["Failed", (count) => text.failedCount(count)],
  ["Starting", (count) => text.startingCount(count)],
  ["Working", (count) => text.workingCount(count)],
  ["Done", (count) => text.finishedCount(count)],
  ["Stopped", (count) => text.endedCount(count)],
];

export function TimelineView({ projectPath }: { projectPath: string }) {
  const { openSession, setActiveSessionId, openDiff } = useActiveSession();
  const shown = useLinger(openSession, PANEL_EXIT_MS);
  const { data: allSessions = [], error: sessionsError } = useSessions();
  const { data: project, error: projectError } = useProject(projectPath);
  const openProject = useOpenProject();
  const { selectProject } = useProjectSelection();
  const resumeSession = useResumeSession();
  const removeSession = useRemoveSession();
  const restoreSession = useRestoreSession();
  const [composing, setComposing] = useState(false);

  const isPlain = project?.branch === null;

  // Rust lists the newest first.
  const sessions = allSessions.filter(({ repoPath }) => repoPath === projectPath).reverse();
  const unmerged = sessions.filter(({ mergedAt }) => !mergedAt);
  const active = sessions.find(({ id }) => id === openSession?.id);
  useSessionOnScreen(active?.id ?? null);
  const inPanel = sessions.find(({ id }) => id === shown?.id);
  const error =
    sessionsError ??
    resumeSession.error ??
    removeSession.error ??
    restoreSession.error ??
    openProject.error ??
    projectError;

  useShortcut("n", () => setComposing(true));
  // One level up: from the session to the timeline, and from there to every project.
  useShortcut("ArrowUp", () => {
    if (composing) return;
    if (active) setActiveSessionId(null);
    else selectProject(null);
  });

  return (
    <div className={styles.view}>
      <TopBar onHome={() => selectProject(null)}>
        <ProjectMenu
          projectPath={projectPath}
          sessions={allSessions}
          onOpen={(path) => openProject.mutate(path)}
          onChooseFolder={() => openProject.mutate(undefined)}
        />
        {unmerged.length >= SUMMARY_FROM && (
          <span className={styles.summary}>
            {SUMMARY.map(([status, label]) => {
              const count = unmerged.filter((session) => session.status === status).length;
              return (
                count > 0 && (
                  <span key={status} data-status={status}>
                    {label(count)}
                  </span>
                )
              );
            })}
          </span>
        )}
        <Button className={styles.newSession} onClick={() => setComposing(true)}>
          <svg width="11" height="11" viewBox="0 0 11 11" aria-hidden>
            <path d="M5.5 0v11M0 5.5h11" stroke="currentColor" strokeWidth="1.5" />
          </svg>
          {text.newSession}
          <kbd>{shortcutLabels.newSession}</kbd>
        </Button>
      </TopBar>
      {error && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <main className={styles.main}>
        <Timeline
          sessions={sessions}
          branch={project?.branch ?? null}
          isPlain={isPlain}
          openId={active?.id ?? null}
          reviewing={openSession?.reviewing ?? false}
          composing={composing}
          onResume={(id) => resumeSession.mutate(id)}
          resumingId={resumeSession.isPending ? resumeSession.variables : null}
          onViewDiff={openDiff}
          onToggle={(id) => setActiveSessionId(id === openSession?.id ? null : id)}
        >
          {inPanel &&
            (shown?.reviewing ? (
              <DiffPanel key={inPanel.id} session={inPanel} />
            ) : (
              <SessionPanel
                key={inPanel.id}
                session={inPanel}
                openPath={shown?.openPath ?? null}
                removing={removeSession.isPending}
                onRemove={() => removeSession.mutate(inPanel)}
              />
            ))}
        </Timeline>
        {sessions.length === 0 && !composing && (
          <div className={styles.empty}>
            <p className={styles.emptyTitle}>{text.noSessions}</p>
            <p>{isPlain && !project.canStartGit ? text.noSessionsHintPlain : text.noSessionsHint}</p>
          </div>
        )}
      </main>
      <Footer>
        <Legend />
      </Footer>
      {removeSession.isSuccess && (
        <RemovedNotice
          key={removeSession.variables.id}
          message={text.removed(sessionTitle(removeSession.variables))}
          onUndo={() => {
            restoreSession.mutate(removeSession.variables.id);
            removeSession.reset();
          }}
          onExpire={removeSession.reset}
        />
      )}
      {composing && (
        <NewSessionDialog
          projectPath={projectPath}
          onCreated={(id) => {
            // Together, so that the terminal can take the focus the dialog was holding.
            setComposing(false);
            setActiveSessionId(id);
          }}
          onClose={() => setComposing(false)}
        />
      )}
    </div>
  );
}
