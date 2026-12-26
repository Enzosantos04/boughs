import type { CSSProperties } from "react";
import { useSettings } from "../../hooks/useSettings";
import { text } from "../../i18n";
import { IDLE_THICKNESS, LANE_SIZES, LINE_SCALES } from "../Timeline/sizes";
import styles from "./Legend.module.css";

/** What the lines of the sessions mean. */
export function Legend() {
  const { appearance } = useSettings();
  const scale = LINE_SCALES[appearance.lineWidth];
  const thickness = (size: number) => ({ "--thickness": `${size * scale}px` }) as CSSProperties;
  return (
    <>
      <span className={styles.working} style={thickness(LANE_SIZES.compact.thickness)}>
        {text.legendWorking}
      </span>
      <span className={styles.idle} style={thickness(IDLE_THICKNESS)}>
        {text.legendIdle}
      </span>
    </>
  );
}
