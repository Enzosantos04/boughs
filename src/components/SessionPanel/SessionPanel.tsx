import type { Session } from "../../api/sessions";
import { useActiveSession, type OpenPath } from "../../context/ActiveSessionContext";
import { errorMessage, failureSentence, folderName, sessionTitle } from "../../format";
import { useFolderDiff } from "../../hooks/useDiff";
import { useOpenOutside } from "../../hooks/useFile";
import { useResumeSession } from "../../hooks/useResumeSession";
import { useSessions } from "../../hooks/useSessions";
import { useStopSession } from "../../hooks/useStopSession";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import { LineCounts } from "../ChangedFiles/LineCounts";
import { FilePanel } from "../FilePanel/FilePanel";
import { PanelHeader } from "../PanelHeader/PanelHeader";
import { Terminal } from "../Terminal/Terminal";
import { getTerminal } from "../Terminal/terminals";
import styles from "./SessionPanel.module.css";

interface SessionPanelProps {
  session: Session;
  /** A file or folder to show next to the terminal. */
  openPath: OpenPath | null;
  removing: boolean;
  onRemove: () => void;
}

export function SessionPanel({ session, openPath, removing, onRemove }: SessionPanelProps) {
  const stopSession = useStopSession();
  const { id, worktree, status, endedAt, parentId } = session;
  const { data: sessions } = useSessions();
  const parent = parentId && sessions?.find((other) => other.id === parentId);
  const resumeSession = useResumeSession();
  const terminal = getTerminal(id);
  const { openDiff, setOpenPath } = useActiveSession();
  const files = useFolderDiff(session).data?.files ?? [];
  const openOutside = useOpenOutside(id);
  const error = resumeSession.error ?? stopSession.error ?? openOutside.error;
  const busy = resumeSession.isPending || removing;

  return (
    <div className={styles.panel} data-terminal={terminal ? true : undefined}>
      <PanelHeader session={session}>
        {files.length > 0 && (
          <Button className={styles.viewDiff} onClick={() => openDiff(id)}>
            {text.viewDiff}
            <LineCounts
              added={files.reduce((total, { added }) => total + added, 0)}
              removed={files.reduce((total, { removed }) => total + removed, 0)}
            />
          </Button>
        )}
        {endedAt ? (
          <>
            <Button
              variant="quiet"
              title={text.removeHint}
              disabled={busy}
              onClick={onRemove}
            >
              {text.remove}
            </Button>
            <Button variant="primary" disabled={busy} onClick={() => resumeSession.mutate(id)}>
              {resumeSession.isPending ? text.resuming : text.resume}
            </Button>
          </>
        ) : (
          <Button
            variant="quiet"
            disabled={stopSession.isPending || stopSession.isSuccess}
            onClick={() => stopSession.mutate(id)}
          >
            {text.endSession}
          </Button>
        )}
      </PanelHeader>
      {error && (
        <p role="alert" className={`${styles.notice} ${styles.error}`}>
          {errorMessage(error)}
        </p>
      )}
      {status === "Failed" && (
        <p className={`${styles.notice} ${styles.error}`}>{failureSentence(session.failure)}</p>
      )}
      {status === "Starting" && (
        <p className={styles.notice}>
          {text.mayBeWaiting}. <span className={styles.muted}>{text.mayBeWaitingHint}</span>
        </p>
      )}
      <div className={styles.content} data-covered={openPath !== null || undefined}>
        {terminal ? (
          <Terminal
            terminal={terminal}
            sessionId={id}
            onPath={(action, { found: { path }, line }) => {
              if (action === "open") setOpenPath({ path, line });
              else openOutside.mutate({ path, inFolder: action === "showInFolder" });
            }}
          />
        ) : (
          <p className={styles.gone}>{text.terminalGone}</p>
        )}
        {openPath && (
          <FilePanel
            sessionId={id}
            open={openPath}
            onOpen={(path) => setOpenPath({ path, line: null })}
            onOpenOutside={(path, inFolder) => openOutside.mutate({ path, inFolder })}
            onClose={() => {
              setOpenPath(null);
              // A covered terminal takes the focus only after it is back on screen.
              requestAnimationFrame(() => terminal?.xterm.focus());
            }}
          />
        )}
      </div>
      <dl className={styles.facts}>
        <Fact label={text.agent} value={session.agent.name} extra />
        {parent && <Fact label={text.startedBy} value={sessionTitle(parent)} />}
        {!worktree && (
          <Fact
            label={text.folder}
            value={folderName(session.repoPath)}
            title={session.repoPath}
          />
        )}
        {worktree && (
          <>
            <Fact label={text.branch} value={worktree.branch} />
            <Fact label={text.basedOn} value={worktree.baseBranch} />
            <Fact
              label={text.folder}
              value={folderName(worktree.path)}
              title={worktree.path}
              extra
            />
          </>
        )}
      </dl>
    </div>
  );
}

function Fact({
  label,
  value,
  title = value,
  extra = false,
}: {
  label: string;
  value: string;
  title?: string;
  /** Goes away when there is little room. */
  extra?: boolean;
}) {
  return (
    <div className={extra ? styles.extra : undefined}>
      <dt>{label}</dt>
      <dd title={title}>{value}</dd>
    </div>
  );
}
