import type { Session } from "../../api/sessions";
import { Button } from "../Button/Button";
import styles from "./Sidebar.module.css";

interface SidebarProps {
  sessions: Session[];
  activeId: string | null;
  /** `null` opens the new session screen. */
  onSelect: (id: string | null) => void;
}

const timeFormat = new Intl.DateTimeFormat("pt-BR", {
  day: "2-digit",
  month: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
});

export function Sidebar({ sessions, activeId, onSelect }: SidebarProps) {
  return (
    <nav className={styles.sidebar} aria-label="Sessões">
      <Button onClick={() => onSelect(null)}>Nova sessão</Button>
      <ul className={styles.list}>
        {sessions.map((session) => (
          <li key={session.id}>
            <button
              type="button"
              className={styles.item}
              aria-current={session.id === activeId}
              title={session.repoPath}
              onClick={() => onSelect(session.id)}
            >
              <span className={styles.name}>{folderName(session.repoPath)}</span>
              <span className={styles.detail}>
                {session.status === "Stopped" ? "Encerrada" : "Aberta"} ·{" "}
                {timeFormat.format(new Date(session.createdAt))}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}

function folderName(path: string) {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}
