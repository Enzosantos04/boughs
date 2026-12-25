import type { Session } from "../../api/sessions";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { errorMessage, failureSentence, folderName } from "../../format";
import { useDiff } from "../../hooks/useDiff";
import { useResumeSession } from "../../hooks/useResumeSession";
import { useStopSession } from "../../hooks/useStopSession";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import { ChangedFiles } from "../ChangedFiles/ChangedFiles";
import { Terminal } from "../Terminal/Terminal";
import { getTerminal } from "../Terminal/terminals";
import styles from "./SessionPanel.module.css";

interface SessionPanelProps {
  session: Session;
  removing: boolean;
  onRemove: () => void;
}

export function SessionPanel({ session, removing, onRemove }: SessionPanelProps) {
  const stopSession = useStopSession();
  const { id, worktree, status, endedAt } = session;
  const resumeSession = useResumeSession();
  const terminal = getTerminal(id);
  const { openDiff } = useActiveSession();
  const files = useDiff(session).data?.files ?? [];
  const viewDiff = files.length > 0 && (
    <Button onClick={() => openDiff(id)}>{text.viewDiff}</Button>
  );
  const error = resumeSession.error ?? stopSession.error;
  const busy = resumeSession.isPending || removing;

  return (
    <>
      {terminal ? (
        <Terminal terminal={terminal} />
      ) : (
        <p className={styles.gone}>{text.terminalGone}</p>
      )}
      <aside className={styles.side}>
        {status === "Failed" && <p className={styles.error}>{failureSentence(session.failure)}</p>}
        {status === "Starting" && (
          <div>
            <p className={styles.heading}>{text.mayBeWaiting}</p>
            <p className={styles.muted}>{text.mayBeWaitingHint}</p>
          </div>
        )}
        {files.length > 0 && (
          <div className={styles.files}>
            <ChangedFiles files={files} onSelect={(path) => openDiff(id, path)} />
          </div>
        )}
        <dl className={styles.facts}>
          <dt>{text.agent}</dt>
          <dd>{session.agent.name}</dd>
          {worktree && (
            <>
              <dt>{text.branch}</dt>
              <dd title={worktree.branch}>{worktree.branch}</dd>
              <dt>{text.basedOn}</dt>
              <dd title={worktree.baseBranch}>{worktree.baseBranch}</dd>
              <dt>{text.folder}</dt>
              <dd title={worktree.path}>{folderName(worktree.path)}</dd>
            </>
          )}
        </dl>
        <div className={styles.actions}>
          {error && (
            <p role="alert" className={styles.error}>
              {errorMessage(error)}
            </p>
          )}
          {endedAt ? (
            <>
              <p className={styles.muted}>{text.removeHint}</p>
              <div className={styles.buttons}>
                <Button variant="primary" disabled={busy} onClick={() => resumeSession.mutate(id)}>
                  {resumeSession.isPending ? text.resuming : text.resume}
                </Button>
                {viewDiff}
                <Button variant="quiet" disabled={busy} onClick={onRemove}>
                  {text.remove}
                </Button>
              </div>
            </>
          ) : (
            <div className={styles.buttons}>
              {viewDiff}
              <Button
                variant={viewDiff ? "quiet" : "secondary"}
                disabled={stopSession.isPending || stopSession.isSuccess}
                onClick={() => stopSession.mutate(id)}
              >
                {text.endSession}
              </Button>
            </div>
          )}
        </div>
      </aside>
    </>
  );
}
