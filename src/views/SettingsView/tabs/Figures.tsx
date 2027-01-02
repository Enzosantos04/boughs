import styles from "./Figures.module.css";

interface Figure {
  label: string;
  value: string;
  hint?: string;
}

/** A few numbers side by side, each one with its name. */
export function Figures({ figures }: { figures: Figure[] }) {
  return (
    <dl className={styles.figures}>
      {figures.map(({ label, value, hint }) => (
        <div key={label} className={styles.figure} title={hint}>
          <dt className={styles.label}>{label}</dt>
          <dd className={styles.value}>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
