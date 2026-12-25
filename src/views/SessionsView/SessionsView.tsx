import type { Session } from "../../api/sessions";
import { Button } from "../../components/Button/Button";
import { Sidebar } from "../../components/Sidebar/Sidebar";
import { Terminal } from "../../components/Terminal/Terminal";
import { getTerminal } from "../../components/Terminal/terminals";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { useRemoveSession } from "../../hooks/useRemoveSession";
import { useSessions } from "../../hooks/useSessions";
import { useStopSession } from "../../hooks/useStopSession";
import { NewSessionView } from "../NewSessionView/NewSessionView";
import styles from "./SessionsView.module.css";

export function SessionsView() {
  const { activeSessionId, setActiveSessionId } = useActiveSession();
  const { data: sessions = [], error } = useSessions();
  const active = sessions.find((session) => session.id === activeSessionId);

  return (
    <div className={styles.layout}>
      <Sidebar
        sessions={sessions}
        activeId={active?.id ?? null}
        onSelect={setActiveSessionId}
      />
      <main className={styles.content}>
        {error && (
          <p role="alert" className={styles.error}>
            {String(error)}
          </p>
        )}
        {active ? <SessionPanel key={active.id} session={active} /> : <NewSessionView />}
      </main>
    </div>
  );
}

function SessionPanel({ session }: { session: Session }) {
  const stopSession = useStopSession();
  const removeSession = useRemoveSession();
  const stopped = session.status === "Stopped";
  const error = stopSession.error ?? removeSession.error;

  return (
    <>
      <header className={styles.header}>
        <strong>{session.agent.name}</strong>
        <span className={styles.path} title={session.repoPath}>
          {session.repoPath}
        </span>
        {session.worktree && (
          <span className={styles.muted} title={session.worktree.path}>
            {session.worktree.branch}, a partir de {session.worktree.baseBranch}
          </span>
        )}
        {stopped ? (
          <>
            <span className={styles.muted}>Encerrada</span>
            <Button
              disabled={removeSession.isPending}
              onClick={() => removeSession.mutate(session.id)}
            >
              Remover da lista
            </Button>
          </>
        ) : (
          <Button
            disabled={stopSession.isPending || stopSession.isSuccess}
            onClick={() => stopSession.mutate(session.id)}
          >
            Encerrar
          </Button>
        )}
      </header>
      {error && (
        <p role="alert" className={styles.error}>
          {String(error)}
        </p>
      )}
      {getTerminal(session.id) ? (
        <Terminal sessionId={session.id} />
      ) : (
        <p className={styles.closed}>
          Esta sessão foi encerrada, e o terminal dela não fica guardado.
        </p>
      )}
    </>
  );
}
