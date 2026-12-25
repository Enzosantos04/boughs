import type { Session } from "../../api/sessions";
import { failureSentence, folderName } from "../../format";
import { useRemoveSession } from "../../hooks/useRemoveSession";
import { useStopSession } from "../../hooks/useStopSession";
import { text } from "../../i18n/en";
import { Button } from "../Button/Button";
import { Terminal } from "../Terminal/Terminal";
import { getTerminal } from "../Terminal/terminals";
import styles from "./SessionPanel.module.css";

export function SessionPanel({ session }: { session: Session }) {
  const stopSession = useStopSession();
  const removeSession = useRemoveSession();
  const { id, worktree, status, endedAt } = session;
  const error = stopSession.error ?? removeSession.error;

  return (
    <>
      {getTerminal(id) ? (
        <Terminal sessionId={id} />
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
              {String(error)}
            </p>
          )}
          {endedAt ? (
            <>
              <p className={styles.muted}>{text.removeHint}</p>
              <Button disabled={removeSession.isPending} onClick={() => removeSession.mutate(id)}>
                {text.remove}
              </Button>
            </>
          ) : (
            <Button
              disabled={stopSession.isPending || stopSession.isSuccess}
              onClick={() => stopSession.mutate(id)}
            >
              {text.endSession}
            </Button>
          )}
        </div>
      </aside>
    </>
  );
}
