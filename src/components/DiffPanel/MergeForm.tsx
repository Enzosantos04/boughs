import { useState } from "react";
import type { Session } from "../../api/sessions";
import { errorMessage, isBusy } from "../../format";
import { useMergeSession } from "../../hooks/useMergeSession";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import styles from "./MergeForm.module.css";

interface MergeFormProps {
  session: Session;
  /** Whether there is something to commit before the merge. */
  uncommitted: boolean;
}

export function MergeForm({ session, uncommitted }: MergeFormProps) {
  const merge = useMergeSession(session.id);
  const [message, setMessage] = useState(session.prompt?.split("\n", 1)[0] ?? "");
  const busy = isBusy(session);
  if (!session.worktree) {
    return (
      <div className={styles.form}>
        <p className={styles.hint}>{text.folderDiffHint}</p>
      </div>
    );
  }
  if (session.parentId) {
    return (
      <div className={styles.form}>
        <p className={styles.hint}>{text.orchestratorMerges}</p>
      </div>
    );
  }

  const hint = busy
    ? text.mergeWhenDone
    : `${uncommitted ? `${text.uncommitted} ` : ""}${text.mergeEndsSession}`;
  return (
    <form
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        merge.mutate(uncommitted ? message : "");
      }}
    >
      {merge.error ? (
        <p role="alert" className={styles.error}>
          {errorMessage(merge.error)}
        </p>
      ) : (
        <p className={styles.hint}>{hint}</p>
      )}
      <div className={styles.row}>
        {uncommitted && (
          <input
            className={styles.message}
            aria-label={text.commitMessage}
            placeholder={text.commitMessage}
            value={message}
            onChange={(event) => setMessage(event.target.value)}
          />
        )}
        <Button
          type="submit"
          variant="primary"
          className={styles.submit}
          disabled={busy || merge.isPending || (uncommitted && !message.trim())}
        >
          {merge.isPending ? text.merging : text.mergeInto(session.worktree.baseBranch)}
        </Button>
      </div>
    </form>
  );
}
