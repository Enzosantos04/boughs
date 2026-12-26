import { text } from "../../i18n";
import styles from "./Stepper.module.css";

interface StepperProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  format?: (value: number) => string;
  onChange: (value: number) => void;
}

/** A number that changes one step at a time. */
export function Stepper({
  label,
  value,
  min,
  max,
  step = 1,
  format = String,
  onChange,
}: StepperProps) {
  const button = (direction: 1 | -1, name: string, path: string) => {
    const atLimit = direction > 0 ? value >= max : value <= min;
    // Without the leftovers of adding 0.1.
    const next = Number(Math.min(max, Math.max(min, value + direction * step)).toFixed(2));
    return (
      <button
        type="button"
        className={styles.button}
        aria-label={name}
        // `disabled` would take the focus away from who got here with the keyboard.
        aria-disabled={atLimit}
        onClick={() => !atLimit && onChange(next)}
      >
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden>
          <path d={path} />
        </svg>
      </button>
    );
  };

  return (
    <div className={styles.stepper} role="group" aria-label={label}>
      {button(-1, text.decrease(label), "M0.5 5h9")}
      <output className={styles.value}>{format(value)}</output>
      {button(1, text.increase(label), "M0.5 5h9M5 0.5v9")}
    </div>
  );
}
