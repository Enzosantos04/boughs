import { useTerminal } from "../../hooks/useTerminal";
import type { TerminalInstance } from "./terminals";
import styles from "./Terminal.module.css";

export function Terminal({ terminal }: { terminal: TerminalInstance }) {
  const ref = useTerminal(terminal);
  return (
    <div className={styles.frame}>
      <div ref={ref} className={styles.container} />
    </div>
  );
}
