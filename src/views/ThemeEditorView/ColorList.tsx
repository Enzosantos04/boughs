import { useState } from "react";
import { ColorPicker } from "../../components/ColorPicker/ColorPicker";
import { text } from "../../i18n";
import type { Theme } from "../../theme/themes";
import styles from "./ColorList.module.css";
import {
  contrastOf,
  editColor,
  formatRatio,
  GROUPS,
  suggestionsFor,
  type ColorName,
} from "./draft";

interface ColorListProps {
  draft: Theme;
  /** What undoing goes back to. */
  original: Theme;
  onChange: (draft: Theme) => void;
}

/** The colors the user can change. A click opens the picker beside the color. */
export function ColorList({ draft, original, onChange }: ColorListProps) {
  const [open, setOpen] = useState<{ name: ColorName; anchor: HTMLElement } | null>(null);

  function note(name: ColorName) {
    const { ratio, isUnderText } = contrastOf(draft, name);
    return (isUnderText ? text.withText : text.onWindow)(formatRatio(ratio));
  }

  return (
    <>
      {(Object.keys(GROUPS) as (keyof typeof GROUPS)[]).map((group) => (
        <section key={group} className={styles.group} aria-labelledby={`colors-${group}`}>
          <h2 id={`colors-${group}`} className={styles.heading}>
            {text.themeGroups[group]}
          </h2>
          {GROUPS[group].map((name) => (
            <button
              key={name}
              type="button"
              className={styles.color}
              aria-haspopup="dialog"
              aria-expanded={open?.name === name}
              onClick={({ currentTarget }) => setOpen({ name, anchor: currentTarget })}
            >
              <span className={styles.swatch} style={{ background: draft.colors[name] }} />
              {text.themeColors[name]}
              <code className={styles.code}>{draft.colors[name]}</code>
            </button>
          ))}
        </section>
      ))}
      {open && (
        <ColorPicker
          key={open.name}
          label={text.themeColors[open.name]}
          anchor={open.anchor}
          value={draft.colors[open.name]}
          original={original.colors[open.name]}
          suggestions={suggestionsFor(original, open.name)}
          note={note(open.name)}
          onChange={(value) => onChange(editColor(draft, original, open.name, value))}
          // The click that closes one may have opened another already.
          onClose={() => setOpen((current) => (current?.name === open.name ? null : current))}
        />
      )}
    </>
  );
}
