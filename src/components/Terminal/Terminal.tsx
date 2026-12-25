import { useTerminal } from "../../hooks/useTerminal";
import styles from "./Terminal.module.css";

export function Terminal({ sessionId }: { sessionId: string }) {
  const ref = useTerminal(sessionId);
  return (
    <div className={styles.frame}>
      <div ref={ref} className={styles.container} />
    </div>
  );
}
