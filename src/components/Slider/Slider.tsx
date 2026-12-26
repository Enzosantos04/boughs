import type { CSSProperties } from "react";
import styles from "./Slider.module.css";

interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  format: (value: number) => string;
  /** Called all along the drag. */
  onChange: (value: number) => void;
}

export function Slider({ label, value, min, max, step, format, onChange }: SliderProps) {
  const filled = { "--filled": (value - min) / (max - min) } as CSSProperties;
  return (
    <div className={styles.slider}>
      <input
        type="range"
        className={styles.input}
        style={filled}
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={label}
        aria-valuetext={format(value)}
        onChange={(event) => onChange(Number(event.target.value))}
      />
      <span className={styles.value}>{format(value)}</span>
    </div>
  );
}
