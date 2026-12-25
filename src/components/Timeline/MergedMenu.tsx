import { useId } from "react";
import type { Session } from "../../api/sessions";
import { formatMoment, sessionTitle } from "../../format";
import { text } from "../../i18n/en";
import styles from "./MergedMenu.module.css";

interface MergedMenuProps {
  /** Every merged session, even from before the visible range. */
  sessions: Session[];
  /** Position of the end of the trunk. */
  left: number;
  top: number;
  onOpen: (id: string) => void;
}

export function MergedMenu({ sessions, left, top, onOpen }: MergedMenuProps) {
  const id = useId();
  return (
    <div className={styles.menu} style={{ left, top }}>
      <button type="button" className={styles.trigger} popoverTarget={id}>
        {text.mergedCount(sessions.length)}
      </button>
      <div id={id} popover="auto" className={styles.list}>
        {[...sessions].reverse().map((session) => (
          <button
            key={session.id}
            type="button"
            className={styles.item}
            popoverTarget={id}
            popoverTargetAction="hide"
            onClick={() => onOpen(session.id)}
          >
            <span className={styles.name}>{sessionTitle(session)}</span>
            <span className={styles.time}>
              {session.mergedAt && formatMoment(session.mergedAt)}
            </span>
          </button>
        ))}
      </div>
    </div>
  );
}
