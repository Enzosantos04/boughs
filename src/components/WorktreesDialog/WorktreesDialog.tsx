import { useLayoutEffect, useRef, useState } from "react";
import type { StoredWorktree } from "../../api/worktrees";
import { errorMessage, folderName, formatMoment, formatSize, sessionTitle } from "../../format";
import { useDeleteWorktrees } from "../../hooks/useWorktrees";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import styles from "./WorktreesDialog.module.css";

/** Chooses which worktrees to delete. The ones with work to lose cannot be chosen. */
export function WorktreesDialog({
  worktrees,
  onClose,
}: {
  worktrees: StoredWorktree[];
  onClose: () => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const { mutate: deleteWorktrees, isPending, error } = useDeleteWorktrees();
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  // One of them may have changed since it was chosen.
  const selected = worktrees.filter(({ sessionId, kept }) => !kept && chosen.has(sessionId));

  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);

  function toggle(id: string) {
    const next = new Set(chosen);
    if (!next.delete(id)) next.add(id);
    setChosen(next);
  }

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby="worktrees-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!isPending) onClose();
      }}
    >
      <header className={styles.header}>
        <h1 id="worktrees-title" className={styles.title}>
          {text.freeSpace}
        </h1>
        <Button variant="quiet" disabled={isPending} onClick={onClose}>
          {text.escToClose}
        </Button>
      </header>
      <p className={styles.hint}>{text.freeSpaceHint}</p>
      <ul className={styles.list}>
        {worktrees.map((worktree) => (
          <li key={worktree.sessionId}>
            <label className={styles.row} data-kept={worktree.kept ? true : undefined}>
              <input
                type="checkbox"
                className={styles.checkbox}
                disabled={worktree.kept !== null || isPending}
                checked={!worktree.kept && chosen.has(worktree.sessionId)}
                onChange={() => toggle(worktree.sessionId)}
              />
              <span className={styles.session}>
                <span className={styles.name}>
                  {sessionTitle({ prompt: worktree.prompt, worktree })}
                </span>
                <span className={styles.muted}>
                  {folderName(worktree.repoPath)} · {state(worktree)}
                </span>
              </span>
              <span className={styles.size}>{formatSize(worktree.size)}</span>
            </label>
          </li>
        ))}
      </ul>
      {error && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <footer className={styles.footer}>
        {selected.length > 0 && (
          <span className={styles.muted}>
            {text.frees(formatSize(selected.reduce((total, { size }) => total + size, 0)))}
          </span>
        )}
        <Button
          variant="primary"
          className={styles.submit}
          disabled={selected.length === 0 || isPending}
          onClick={() => deleteWorktrees(selected.map(({ sessionId }) => sessionId))}
        >
          {isPending ? text.deleting : text.deleteWorktrees(selected.length)}
        </Button>
      </footer>
    </dialog>
  );
}

function state({ kept, merged, updatedAt }: StoredWorktree) {
  if (kept) return text.kept[kept];
  return `${merged ? text.merged : text.notMerged} · ${text.endedAt(formatMoment(updatedAt))}`;
}
