import { useTerminal } from "../../hooks/useTerminal";
import { useTerminalLinks } from "../../hooks/useTerminalLinks";
import { PathMenu, type PathAction } from "../PathMenu/PathMenu";
import type { PathLink } from "./links";
import type { TerminalInstance } from "./terminals";
import styles from "./Terminal.module.css";

interface TerminalProps {
  terminal: TerminalInstance;
  sessionId: string;
  /** For the paths that show up in it. */
  onPath: (action: PathAction, link: PathLink) => void;
}

export function Terminal({ terminal, sessionId, onPath }: TerminalProps) {
  const ref = useTerminal(terminal);
  const { menu, keepMenu, leaveMenu, closeMenu } = useTerminalLinks(
    terminal,
    sessionId,
    (link, inApp) => onPath(!inApp ? "open" : link.found.canOpen ? "openInApp" : "showInFolder", link),
  );
  return (
    <div className={styles.frame}>
      <div ref={ref} className={styles.container} />
      {menu && (
        <PathMenu
          key={menu.link.id}
          found={menu.link.found}
          box={menu.box}
          onAction={(action) => {
            closeMenu();
            onPath(action, menu.link);
          }}
          onMouseOver={keepMenu}
          onMouseLeave={leaveMenu}
        />
      )}
    </div>
  );
}
