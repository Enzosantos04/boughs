import { useState } from "react";
import type { ChangedFile } from "../../api/diff";
import type { Session } from "../../api/sessions";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { useFileDiff, useFolderDiff } from "../../hooks/useDiff";
import { errorMessage } from "../../format";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import { ChangedFiles } from "../ChangedFiles/ChangedFiles";
import { PanelHeader } from "../PanelHeader/PanelHeader";
import styles from "./DiffPanel.module.css";
import { FileLines } from "./FileLines";
import { MergeForm } from "./MergeForm";

export function DiffPanel({ session }: { session: Session }) {
  const { setActiveSessionId } = useActiveSession();
  const { data: diff, error } = useFolderDiff(session);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);
  const file = diff?.files.find(({ path }) => path === selectedPath) ?? diff?.files[0];

  return (
    <>
      <PanelHeader session={session}>
        <Button onClick={() => setActiveSessionId(session.id)}>{text.openTerminal}</Button>
      </PanelHeader>
      {diff && file ? (
        <div className={styles.review}>
          <nav className={styles.files}>
            <ChangedFiles
              files={diff.files}
              selectedPath={file.path}
              folders
              onSelect={setSelectedPath}
            />
          </nav>
          <section className={styles.content}>
            <p className={styles.path}>
              {file.oldPath ? text.renamedFrom(file.oldPath, file.path) : file.path}
            </p>
            <FileContent key={file.path} session={session} file={file} />
            <MergeForm session={session} uncommitted={diff.uncommitted} />
          </section>
        </div>
      ) : (
        <div className={styles.empty}>
          {error ? (
            <p role="alert" className={styles.error}>
              {errorMessage(error)}
            </p>
          ) : (
            diff && <p>{text.noChanges}</p>
          )}
        </div>
      )}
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
