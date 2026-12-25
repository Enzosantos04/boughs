import type { Session } from "../../api/sessions";
import { Button } from "../../components/Button/Button";
import { Terminal } from "../../components/Terminal/Terminal";
import { disposeTerminal } from "../../components/Terminal/terminals";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { useSessions } from "../../hooks/useSessions";
import { useStopSession } from "../../hooks/useStopSession";
import { NewSessionView } from "../NewSessionView/NewSessionView";
import styles from "./SessionsView.module.css";

export function SessionsView() {
  const { activeSessionId } = useActiveSession();
  const { data: sessions } = useSessions();
  const active = sessions?.find((session) => session.id === activeSessionId);

  return active ? <OpenSession session={active} /> : <NewSessionView />;
}

function OpenSession({ session }: { session: Session }) {
  const { setActiveSessionId } = useActiveSession();
  const stopSession = useStopSession();
  const stopped = session.status === "Stopped";

  function close() {
    setActiveSessionId(null);
    disposeTerminal(session.id);
  }

  return (
    <main className={styles.session}>
      <header className={styles.header}>
        <strong>{session.agent.name}</strong>
        <span className={styles.path} title={session.cwd}>
          {session.cwd}
        </span>
        {stopped && <span className={styles.stopped}>Encerrada</span>}
        {stopped ? (
          <Button onClick={close}>Fechar</Button>
        ) : (
          <Button
            disabled={stopSession.isPending || stopSession.isSuccess}
            onClick={() => stopSession.mutate(session.id)}
          >
            Encerrar
          </Button>
        )}
      </header>
      <Terminal sessionId={session.id} />
    </main>
  );
}
