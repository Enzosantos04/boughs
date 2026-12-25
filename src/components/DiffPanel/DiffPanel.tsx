import { useState } from "react";
import type { ChangedFile } from "../../api/diff";
import type { Session } from "../../api/sessions";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { useDiff, useFileDiff } from "../../hooks/useDiff";
import { errorMessage } from "../../format";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import { ChangedFiles } from "../ChangedFiles/ChangedFiles";
import styles from "./DiffPanel.module.css";
import { FileLines } from "./FileLines";
import { MergeForm } from "./MergeForm";

interface DiffPanelProps {
  session: Session;
  /** File to start from. `null` for the first one. */
  initialPath: string | null;
}

export function DiffPanel({ session, initialPath }: DiffPanelProps) {
  const { setActiveSessionId } = useActiveSession();
  const { data: diff, error } = useDiff(session);
  const [selectedPath, setSelectedPath] = useState(initialPath);
  const file = diff?.files.find(({ path }) => path === selectedPath) ?? diff?.files[0];
  const openTerminal = (
    <Button variant="quiet" onClick={() => setActiveSessionId(session.id)}>
      {text.openTerminal}
    </Button>
  );

  if (!diff || !file) {
    return (
      <div className={styles.empty}>
        {error ? (
          <p role="alert" className={styles.error}>
            {errorMessage(error)}
          </p>
        ) : (
          diff && <p>{text.noChanges}</p>
        )}
        {openTerminal}
      </div>
    );
  }
  return (
    <>
      <nav className={styles.files}>
        <ChangedFiles
          files={diff.files}
          selectedPath={file.path}
          folders
          onSelect={setSelectedPath}
        />
      </nav>
      <section className={styles.content}>
        <header className={styles.header}>
          <span className={styles.path}>
            {file.oldPath ? text.renamedFrom(file.oldPath, file.path) : file.path}
          </span>
          {openTerminal}
        </header>
        <FileContent key={file.path} session={session} file={file} />
        <MergeForm session={session} uncommitted={diff.uncommitted} />
      </section>
    </>
  );
}

function FileContent({ session, file }: { session: Session; file: ChangedFile }) {
  const { data: diff, error } = useFileDiff(session, file);
  if (error) {
    return (
      <p role="alert" className={`${styles.note} ${styles.error}`}>
        {errorMessage(error)}
      </p>
    );
  }
  if (!diff) return <div className={styles.note} />;
  if (diff.hunks.length === 0) {
    return <p className={styles.note}>{file.binary ? text.binaryFile : text.noLines}</p>;
  }
  return <FileLines diff={diff} />;
}
