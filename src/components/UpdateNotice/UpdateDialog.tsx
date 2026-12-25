import { useLayoutEffect, useRef } from "react";
import { errorMessage, isBusy } from "../../format";
import { useSessions } from "../../hooks/useSessions";
import { useInstallUpdate } from "../../hooks/useUpdate";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import styles from "./UpdateDialog.module.css";

/** Says what the update interrupts before it starts. */
export function UpdateDialog({ version, onClose }: { version: string; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const { data: sessions = [] } = useSessions();
  const { install, isInstalling, percent, error } = useInstallUpdate();
  const open = sessions.filter(({ endedAt }) => !endedAt);
  const busy = open.filter(isBusy);

  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby="update-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!isInstalling) onClose();
      }}
    >
      <h1 id="update-title" className={styles.title}>
        {text.updateAvailable(version)}
      </h1>
      <p>{text.updateHint}</p>
      {open.length > 0 && (
        <p className={styles.sessions}>
          {busy.length > 0 && <strong>{text.updateInterrupts(busy.length)} </strong>}
          {text.updateEndsSessions(open.length)}
        </p>
      )}
      {error && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <footer className={styles.footer}>
        <Button variant="quiet" disabled={isInstalling} onClick={onClose}>
          {text.escToCancel}
        </Button>
        <Button variant="primary" disabled={isInstalling} onClick={install}>
          {isInstalling ? text.downloading(percent) : text.updateAndRestart}
        </Button>
      </footer>
    </dialog>
  );
}
