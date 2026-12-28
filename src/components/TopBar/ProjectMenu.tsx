import { useId } from "react";
import type { Session } from "../../api/sessions";
import { folderName } from "../../format";
import { useProjects } from "../../hooks/useProjects";
import { text } from "../../i18n";
import styles from "./ProjectMenu.module.css";

interface ProjectMenuProps {
  projectPath: string;
  /** From every project. */
  sessions: Session[];
  onOpen: (path: string) => void;
  onChooseFolder: () => void;
}

export function ProjectMenu({ projectPath, sessions, onOpen, onChooseFolder }: ProjectMenuProps) {
  const id = useId();
  const { data: projects = [] } = useProjects();
  const known = projects.map(({ path }) => path);
  // One that was just opened may not be on the list yet.
  const paths = known.includes(projectPath) ? known : [projectPath, ...known];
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
              if (path !== projectPath) onOpen(path);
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
