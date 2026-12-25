import { useState } from "react";
import { useUpdate } from "../../hooks/useUpdate";
import { text } from "../../i18n";
import { UpdateDialog } from "./UpdateDialog";
import styles from "./UpdateNotice.module.css";

/** Only shows when there is a new version. */
export function UpdateNotice() {
  const version = useUpdate();
  const [isOpen, setOpen] = useState(false);
  if (!version) return null;
  return (
    <span className={styles.notice}>
      {text.updateAvailable(version)}
      <button type="button" className={styles.button} onClick={() => setOpen(true)}>
        {text.update}
      </button>
      {isOpen && <UpdateDialog version={version} onClose={() => setOpen(false)} />}
    </span>
  );
}
