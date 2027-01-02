import { useRef, useState } from "react";
import { flushSync } from "react-dom";
import type { StoredWorktree } from "../../../api/worktrees";
import { Button } from "../../../components/Button/Button";
import { errorMessage, folderName, formatMoment, formatSize, sessionTitle } from "../../../format";
import { useDeleteWorktrees } from "../../../hooks/useWorktrees";
import { text } from "../../../i18n";
import styles from "./WorktreesSpace.module.css";

/** The others wait for a click. */
const LARGEST = 4;

interface WorktreesSpaceProps {
  /** At least one. The largest first. */
  worktrees: StoredWorktree[];
  /** From reading them again. */
  readError: Error | null;
}

/** Chooses which worktrees to delete. The ones with work to lose cannot be chosen. */
export function WorktreesSpace({ worktrees, readError }: WorktreesSpaceProps) {
  const { mutate: deleteWorktrees, isPending, error: deleteError } = useDeleteWorktrees();
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const [showsAll, setShowsAll] = useState(false);
  const listRef = useRef<HTMLUListElement>(null);
  // One of them may have changed since it was chosen.
  const isSelected = ({ sessionId, kept }: StoredWorktree) => !kept && chosen.has(sessionId);
  const selected = worktrees.filter(isSelected);
  // A single one takes the same space as the button that shows it.
  const shown = showsAll || worktrees.length <= LARGEST + 1 ? worktrees : worktrees.slice(0, LARGEST);
  const hidden = worktrees.slice(shown.length);
  const error = deleteError ?? readError;

  function toggle(id: string) {
    const next = new Set(chosen);
    if (!next.delete(id)) next.add(id);
    setChosen(next);
  }

  function showAll() {
    flushSync(() => setShowsAll(true));
    // The button is gone: the focus goes on from the first new row.
    (listRef.current?.children[LARGEST] as HTMLElement | undefined)?.focus();
  }

  return (
    <>
      <div className={styles.top}>
        <div className={styles.summary}>
          <p className={styles.total}>
            {text.worktreesUse(worktrees.length, formatSize(sizeOf(worktrees)))}
          </p>
          <p className={styles.muted}>{text.endKeepsWorktree}</p>
        </div>
        {selected.length > 0 && (
          <span className={styles.muted}>{text.frees(formatSize(sizeOf(selected)))}</span>
        )}
        <Button
          variant="primary"
          disabled={selected.length === 0 || isPending}
          onClick={() => deleteWorktrees(selected.map(({ sessionId }) => sessionId))}
        >
          {isPending ? text.deleting : text.deleteWorktrees(selected.length)}
        </Button>
      </div>
      {error && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <SpaceBar
        selected={partsOf(worktrees, isSelected)}
        others={partsOf(worktrees, (worktree) => !isSelected(worktree))}
      />
      <ul ref={listRef} className={styles.list}>
        {shown.map((worktree) => {
          const title = sessionTitle({ prompt: worktree.prompt, worktree });
          return (
            <li key={worktree.sessionId} className={styles.item} tabIndex={-1}>
              <label className={styles.row} data-kept={worktree.kept ? true : undefined}>
                <input
                  type="checkbox"
                  className={styles.checkbox}
                  disabled={worktree.kept !== null || isPending}
                  checked={isSelected(worktree)}
                  onChange={() => toggle(worktree.sessionId)}
                />
                <span className={styles.name} title={title}>
                  {title}
                </span>
                <span className={styles.state}>
                  {folderName(worktree.repoPath)} · {state(worktree)}
                </span>
                <span className={styles.size}>{formatSize(worktree.size)}</span>
              </label>
            </li>
          );
        })}
      </ul>
      {hidden.length > 0 && (
        <button type="button" className={styles.more} onClick={showAll}>
          <svg width="10" height="6" viewBox="0 0 10 6" aria-hidden>
            <path d="M1 1l4 4 4-4" />
          </svg>
          {text.moreWorktrees(hidden.length, formatSize(sizeOf(hidden)))}
        </button>
      )}
    </>
  );
}

/** How much each one takes, with the chosen ones first. The rows say the same in words. */
function SpaceBar({ selected, others }: { selected: number[]; others: number[] }) {
  return (
    <div className={styles.bar} aria-hidden>
      {selected.map((size, index) => (
        <span key={`selected-${index}`} data-selected style={{ flexGrow: size }} />
      ))}
      {others.map((size, index) => (
        <span key={index} style={{ flexGrow: size }} />
      ))}
    </div>
  );
}

/** The size of each of the largest ones that match, and of all the smaller ones together. */
function partsOf(worktrees: StoredWorktree[], matches: (worktree: StoredWorktree) => boolean) {
  const largest = worktrees.slice(0, LARGEST).filter(matches);
  const smaller = worktrees.slice(LARGEST).filter(matches);
  return [...largest.map(({ size }) => size), sizeOf(smaller)].filter((size) => size > 0);
}

function sizeOf(worktrees: StoredWorktree[]) {
  return worktrees.reduce((total, { size }) => total + size, 0);
}

function state({ kept, merged, updatedAt }: StoredWorktree) {
  if (kept) return text.kept[kept];
  return `${merged ? text.merged : text.notMerged} · ${text.endedAt(formatMoment(updatedAt))}`;
}
