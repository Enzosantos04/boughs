import { text } from "../../i18n/en";
import styles from "./Legend.module.css";

/** What the lines of the sessions mean. */
export function Legend() {
  return (
    <>
      <span className={styles.working}>{text.legendWorking}</span>
      <span className={styles.idle}>{text.legendIdle}</span>
    </>
  );
}
