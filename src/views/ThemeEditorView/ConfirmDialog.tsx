import { useLayoutEffect, useRef } from "react";
import { Button } from "../../components/Button/Button";
import { errorMessage } from "../../format";
import { text } from "../../i18n";
import styles from "./ConfirmDialog.module.css";

interface ConfirmDialogProps {
  title: string;
  hint: string;
  /** What the button does. */
  action: string;
  isPending: boolean;
  error: unknown;
  onConfirm: () => void;
  onClose: () => void;
}

/** Asks before the user loses something. */
export function ConfirmDialog({
  title,
  hint,
  action,
  isPending,
  error,
  onConfirm,
  onClose,
}: ConfirmDialogProps) {
  const ref = useRef<HTMLDialogElement>(null);

  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    return () => dialog?.close();
  }, []);

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby="confirm-title"
      aria-describedby="confirm-hint"
      onCancel={(event) => {
        event.preventDefault();
        if (!isPending) onClose();
      }}
    >
      <h1 id="confirm-title" className={styles.title}>
        {title}
      </h1>
      <p id="confirm-hint">{hint}</p>
      {error !== null && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <footer className={styles.footer}>
        <Button variant="quiet" disabled={isPending} onClick={onClose}>
          {text.keepEditing}
        </Button>
        <Button variant="primary" disabled={isPending} onClick={onConfirm}>
          {action}
        </Button>
      </footer>
    </dialog>
  );
}
