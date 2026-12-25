import styles from "./UsageBar.module.css";

/** The same drawing as the lines of the sessions: thin, and thick where it was used. */
export function UsageBar({
  width,
  thickness,
  percent,
}: {
  width: number;
  thickness: number;
  percent: number;
}) {
  const height = thickness + 2;
  const y = height / 2;
  const start = thickness / 2;
  const end = start + (percent / 100) * (width - thickness);
  return (
    // Narrower than `width` if there is no room.
    <svg
      className={styles.bar}
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      aria-hidden
    >
      <path className={styles.track} d={`M0 ${y}H${width}`} />
      {percent > 0 && (
        <path
          className={styles.used}
          strokeWidth={thickness}
          d={`M${start} ${y}H${Math.max(start + 0.01, end)}`}
        />
      )}
    </svg>
  );
}
