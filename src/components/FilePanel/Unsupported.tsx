import type { OpenedPath } from "../../api/files";
import { formatSize } from "../../format";
import { text } from "../../i18n";
import { fileManager } from "../../platform";
import { Button } from "../Button/Button";
import styles from "./Unsupported.module.css";

interface UnsupportedProps {
  reason: string;
  opened: OpenedPath;
  onOpenOutside: (inFolder: boolean) => void;
}

/** For the files that only other apps can show. */
export function Unsupported({ reason, opened, onOpenOutside }: UnsupportedProps) {
  return (
    <div className={styles.message}>
      <p>{reason}</p>
      {opened.size !== null && <p className={styles.size}>{formatSize(opened.size)}</p>}
      <div className={styles.actions}>
        {opened.canOpen && (
          <Button onClick={() => onOpenOutside(false)}>{text.openInDefaultApp}</Button>
        )}
        <Button onClick={() => onOpenOutside(true)}>{text.showInFolder[fileManager]}</Button>
      </div>
    </div>
  );
}
