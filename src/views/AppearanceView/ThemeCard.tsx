import { useId } from "react";
import { text } from "../../i18n";
import { isBuiltIn, themeName, type Theme } from "../../theme/themes";
import styles from "./ThemeCard.module.css";
import { ThemePreview } from "./ThemePreview";

interface ThemeCardProps {
  theme: Theme;
  /** Of the radio group. */
  group: string;
  checked: boolean;
  /** Whether the choice of this group is the one in use, now or when the system changes. */
  inUse: boolean;
  note?: string;
  onChoose: () => void;
  onEdit: () => void;
}

export function ThemeCard({
  theme,
  group,
  checked,
  inUse,
  note,
  onChoose,
  onEdit,
}: ThemeCardProps) {
  const id = useId();
  const noteId = useId();
  const name = themeName(theme);
  return (
    <div className={styles.card}>
      <label className={styles.choice} data-in-use={inUse || undefined}>
        <input
          id={id}
          type="radio"
          className={styles.input}
          name={group}
          checked={checked}
          aria-describedby={note && noteId}
          onChange={onChoose}
        />
        <ThemePreview theme={theme} />
      </label>
      <div className={styles.caption}>
        <label htmlFor={id} className={styles.name} title={name}>
          {name}
        </label>
        <span className={styles.notes}>
          {note && (
            <span id={noteId} className={styles.note} data-in-use={(checked && inUse) || undefined}>
              {note}
            </span>
          )}
          {!isBuiltIn(theme) && (
            <button
              type="button"
              className={styles.edit}
              aria-label={text.editTheme(name)}
              onClick={onEdit}
            >
              {text.edit}
            </button>
          )}
        </span>
      </div>
    </div>
  );
}
