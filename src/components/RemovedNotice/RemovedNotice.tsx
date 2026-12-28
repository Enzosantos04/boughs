import { useEffect, useEffectEvent, useState } from "react";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import styles from "./RemovedNotice.module.css";

const VISIBLE_MS = 10_000;

interface RemovedNoticeProps {
  message: string;
  onUndo: () => void;
  onExpire: () => void;
}

/** Offers to undo the removal for a while. */
export function RemovedNotice({ message, onUndo, onExpire }: RemovedNoticeProps) {
  // Does not vanish from under the pointer.
  const [held, setHeld] = useState(false);
  const expire = useEffectEvent(onExpire);
  useEffect(() => {
    if (held) return;
    const timer = setTimeout(() => expire(), VISIBLE_MS);
    return () => clearTimeout(timer);
  }, [held]);

  return (
    <div
      role="status"
      className={styles.notice}
      onPointerEnter={() => setHeld(true)}
      onPointerLeave={() => setHeld(false)}
    >
      <span className={styles.message}>{message}</span>
      <Button className={styles.undo} onClick={onUndo}>
        {text.undo}
      </Button>
    </div>
  );
}
