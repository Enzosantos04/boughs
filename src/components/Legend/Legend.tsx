import { text } from "../../i18n/en";
import styles from "./Legend.module.css";

export function Legend() {
  return (
    <footer className={styles.legend}>
      <span className={styles.working}>{text.legendWorking}</span>
      <span className={styles.idle}>{text.legendIdle}</span>
    </footer>
  );
}
