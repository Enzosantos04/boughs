import { useLayoutEffect, useRef } from "react";
import type { RecentProject } from "../../api/projects";
import { errorMessage, folderName } from "../../format";
import { useRemoveProject } from "../../hooks/useRemoveProject";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import styles from "./RemoveProjectDialog.module.css";

interface RemoveProjectDialogProps {
  project: RecentProject;
  /** How many sessions are open. */
  openCount: number;
  onClose: () => void;
}

/** Asks before ending the sessions of a project. Goes away with the project. */
export function RemoveProjectDialog({ project, openCount, onClose }: RemoveProjectDialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const { mutate: removeProject, isPending, error } = useRemoveProject();

  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby="remove-project-title"
      aria-describedby="remove-project-hint"
      onCancel={(event) => {
        event.preventDefault();
        if (!isPending) onClose();
      }}
      // The browser may close it with Esc anyway, and the result would not show.
      onClose={({ currentTarget }) => {
        if (currentTarget.open) return;
        if (isPending) currentTarget.showModal();
        else onClose();
      }}
    >
      <h1 id="remove-project-title" className={styles.title}>
        {text.removeProjectTitle(folderName(project.path))}
      </h1>
      <p id="remove-project-hint">{text.removeProjectHint(openCount)}</p>
      {error && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <footer className={styles.footer}>
        <Button variant="quiet" disabled={isPending} onClick={onClose}>
          {text.cancel}
        </Button>
        <Button
          variant="primary"
          disabled={isPending}
          onClick={() => removeProject({ project, endSessions: true })}
        >
          {isPending ? text.endingSessions : text.endAndRemove}
        </Button>
      </footer>
    </dialog>
  );
}
