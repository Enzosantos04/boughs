import { Fragment, useId, useState } from "react";
import { ColorPicker } from "../../components/ColorPicker/ColorPicker";
import { text } from "../../i18n";
import { SESSION_COLORS, type Theme } from "../../theme/themes";
import styles from "./AnsiColors.module.css";

/** The color being changed, and what it was before. */
interface Picking {
  index: number;
  anchor: HTMLElement;
  original: string;
}

export function AnsiColors({
  colors,
  theme,
  onChange,
}: {
  colors: string[];
  theme: Theme;
  onChange: (colors: string[]) => void;
}) {
  const [picking, setPicking] = useState<Picking | null>(null);
  const titleId = useId();
  const suggestions = [...new Set(SESSION_COLORS.map((name) => theme.colors[name]))];

  return (
    <div className={styles.group} role="group" aria-labelledby={titleId}>
      <div className={styles.top}>
        <span id={titleId} className={styles.title}>
          {text.ansiColors}
        </span>
        <span className={styles.hint}>{text.ansiColorsHint}</span>
      </div>
      <div className={styles.colors}>
        {colors.map((color, index) => (
          <Fragment key={index}>
            <button
              type="button"
              className={styles.color}
              style={{ background: color }}
              title={text.ansiNames[index]}
              aria-label={text.ansiNames[index]}
              aria-haspopup="dialog"
              onClick={({ currentTarget }) =>
                setPicking({ index, anchor: currentTarget, original: color })
              }
            />
            {/* Right after its button, so that Tab goes into it. */}
            {picking?.index === index && (
              <ColorPicker
                label={text.ansiNames[index]}
                anchor={picking.anchor}
                value={color}
                original={picking.original}
                suggestions={suggestions}
                onChange={(value) => onChange(colors.map((old, at) => (at === index ? value : old)))}
                // Another one may be open by the time this one says it closed.
                onClose={() => setPicking((now) => (now?.index === index ? null : now))}
              />
            )}
          </Fragment>
        ))}
      </div>
    </div>
  );
}
