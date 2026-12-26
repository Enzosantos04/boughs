import type { ReactNode } from "react";
import type { Session } from "../../api/sessions";
import { useActiveSession } from "../../context/ActiveSessionContext";
import { sessionTitle } from "../../format";
import { text } from "../../i18n";
import { shortcutLabels } from "../../platform";
import { Button } from "../Button/Button";
import styles from "./PanelHeader.module.css";

interface PanelHeaderProps {
  session: Session;
  /** Its actions. */
  children: ReactNode;
}

/** Top of the panel of the open session. */
export function PanelHeader({ session, children }: PanelHeaderProps) {
  const { setActiveSessionId } = useActiveSession();
  const title = sessionTitle(session);
  return (
    <header className={styles.header}>
      <Button
        variant="quiet"
        className={styles.back}
        aria-label={text.collapse}
        title={`${text.collapse} ${shortcutLabels.up}`}
        onClick={() => setActiveSessionId(null)}
      >
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
          <path
            d="M7.5 2L3.5 6l4 4"
            fill="none"
            stroke="currentColor"
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth="1.5"
          />
        </svg>
      </Button>
      <h2 className={styles.title} title={title}>
        {title}
      </h2>
      {children}
    </header>
  );
}
