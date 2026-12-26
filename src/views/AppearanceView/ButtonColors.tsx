import { useId } from "react";
import type { ButtonColor } from "../../api/settings";
import { text } from "../../i18n";
import type { Theme } from "../../theme/themes";
import styles from "./ButtonColors.module.css";

const COLORS: ButtonColor[] = ["theme", "pink", "blue", "green", "purple", "orange"];

/** The colors that the main buttons can have in this theme. */
export function ButtonColors({
  theme: { colors },
  value,
  onChange,
}: {
  theme: Theme;
  value: ButtonColor;
  onChange: (value: ButtonColor) => void;
}) {
  const name = useId();
  return (
    <div className={styles.colors} role="radiogroup" aria-label={text.buttonColor}>
      {COLORS.map((color) => (
        <input
          key={color}
          type="radio"
          className={styles.color}
          style={{ color: color === "theme" ? colors.text : colors[color] }}
          name={name}
          checked={color === value}
          aria-label={text.buttonColors[color]}
          title={text.buttonColors[color]}
          onChange={() => onChange(color)}
        />
      ))}
    </div>
  );
}
