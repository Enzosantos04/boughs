import type { Session } from "../../api/sessions";
import { folderName } from "../../format";
import { useNow } from "../../hooks/useNow";
import { useRemoveSession } from "../../hooks/useRemoveSession";
import { useStopSession } from "../../hooks/useStopSession";
import { text } from "../../i18n/en";
import { Button } from "../Button/Button";
import { Terminal } from "../Terminal/Terminal";
import { getTerminal } from "../Terminal/terminals";
import styles from "./SessionPanel.module.css";

/** Until the hooks report the real status, only a new session gets the reminder. */
const TRUST_REMINDER_MS = 2 * 60_000;

export function SessionPanel({ session }: { session: Session }) {
  const now = useNow();
  const stopSession = useStopSession();
  const removeSession = useRemoveSession();
  const { id, worktree, endedAt } = session;
  const error = stopSession.error ?? removeSession.error;
  const isNew = !endedAt && now - Date.parse(session.createdAt) < TRUST_REMINDER_MS;

  return (
    <>
      {getTerminal(id) ? (
        <Terminal sessionId={id} />
      ) : (
        <p className={styles.gone}>{text.terminalGone}</p>
      )}
      <aside className={styles.side}>
        {isNew && (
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
