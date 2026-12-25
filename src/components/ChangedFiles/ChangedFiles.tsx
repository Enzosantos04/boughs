import type { ChangedFile } from "../../api/diff";
import { fileName, parentFolder } from "../../format";
import { text } from "../../i18n/en";
import styles from "./ChangedFiles.module.css";
import { LineCounts } from "./LineCounts";

/** More than this is probably a folder that should be in `.gitignore`. */
const MAX_FILES = 300;

interface ChangedFilesProps {
  files: ChangedFile[];
  selectedPath?: string;
  /** Shows the folder of each file under its name. */
  folders?: boolean;
  onSelect: (path: string) => void;
}

export function ChangedFiles({ files, selectedPath, folders, onSelect }: ChangedFilesProps) {
  return (
    <div>
      <p className={styles.count}>{text.fileCount(files.length)}</p>
      <ul className={styles.list}>
        {files.slice(0, MAX_FILES).map(({ path, oldPath, added, removed }) => (
          <li key={path}>
            <button
              type="button"
              className={styles.file}
              aria-current={path === selectedPath || undefined}
              title={oldPath ? text.renamedFrom(oldPath, path) : path}
              onClick={() => onSelect(path)}
            >
              <span className={styles.name}>{fileName(path)}</span>
              <LineCounts added={added} removed={removed} />
              {folders && <span className={styles.folder}>{parentFolder(path)}</span>}
            </button>
          </li>
        ))}
      </ul>
      {files.length > MAX_FILES && (
        <p className={styles.count}>{text.moreFiles(files.length - MAX_FILES)}</p>
      )}
    </div>
  );
}
