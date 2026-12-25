import styles from "./LineCounts.module.css";

/** How many lines were added and removed, as in `+7 −3`. */
export function LineCounts({ added, removed }: { added: number; removed: number }) {
  return (
    <span className={styles.counts}>
      {added > 0 && <span className={styles.added}>+{added}</span>}
      {removed > 0 && <span className={styles.removed}>−{removed}</span>}
    </span>
  );
}
