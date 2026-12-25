import { useId } from "react";
import type { Session } from "../../api/sessions";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { useProjectSelection } from "../../context/ProjectContext";
import { folderName } from "../../format";
import { text } from "../../i18n/en";
import styles from "./ProjectMenu.module.css";

interface ProjectMenuProps {
  projectPath: string;
  /** From every project. */
  sessions: Session[];
  onChooseFolder: () => void;
}

export function ProjectMenu({ projectPath, sessions, onChooseFolder }: ProjectMenuProps) {
  const id = useId();
  const { selectProject } = useProjectSelection();
  const { setActiveSessionId } = useActiveSession();
  const paths = [...new Set([projectPath, ...sessions.map(({ repoPath }) => repoPath)])];
  // Another project asking for the user matters more than how many sessions it has.
  const summary = (path: string) => {
    const open = sessions.filter(({ repoPath, endedAt }) => repoPath === path && !endedAt);
    const waiting = open.filter(({ status }) => status === "NeedsYou").length;
    if (waiting > 0) return text.needsYouCount(waiting);
    return open.length > 0 ? text.openCount(open.length) : null;
  };

  return (
    <div className={styles.menu}>
      <button
        type="button"
        className={styles.trigger}
        popoverTarget={id}
        aria-label={`${text.switchProject}: ${folderName(projectPath)}`}
        title={projectPath}
      >
        {folderName(projectPath)}
        <svg width="10" height="6" viewBox="0 0 10 6" aria-hidden>
          <path d="M1 1l4 4 4-4" fill="none" stroke="currentColor" strokeWidth="1.4" />
        </svg>
      </button>
      <div id={id} popover="auto" className={styles.list}>
        {paths.map((path) => (
          <button
            key={path}
            type="button"
            className={styles.item}
            popoverTarget={id}
            popoverTargetAction="hide"
            aria-current={path === projectPath}
            title={path}
            onClick={() => {
              if (path === projectPath) return;
              setActiveSessionId(null);
              selectProject(path);
            }}
          >
            <span className={styles.name}>{folderName(path)}</span>
            <span className={styles.count}>{summary(path)}</span>
          </button>
        ))}
        <hr className={styles.divider} />
        <button
          type="button"
          className={styles.item}
          popoverTarget={id}
          popoverTargetAction="hide"
          onClick={onChooseFolder}
        >
          {text.chooseFolderEllipsis}
        </button>
      </div>
    </div>
  );
}
