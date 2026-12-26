import { Component, Suspense, type ReactNode } from "react";
import { useFonts } from "../../hooks/useThemes";
import styles from "./FontPicker.module.css";

interface FontPickerProps {
  /** `null` for the default one. */
  value: string | null;
  onChange: (font: string | null) => void;
  label: string;
  defaultLabel: string;
  monospacedOnly?: boolean;
}

/** One of the fonts of the system. While they load, or if they cannot, it only shows the current one. */
export function FontPicker({ monospacedOnly = false, ...props }: FontPickerProps) {
  const current = <Select {...props} fonts={[]} disabled />;
  return (
    <Fallback content={current}>
      <Suspense fallback={current}>
        <LoadedPicker {...props} monospacedOnly={monospacedOnly} />
      </Suspense>
    </Fallback>
  );
}

function LoadedPicker({ monospacedOnly, ...props }: FontPickerProps) {
  const fonts = useFonts().filter((font) => font.monospaced || !monospacedOnly);
  return <Select {...props} fonts={fonts.map(({ name }) => name)} />;
}

function Select({
  value,
  onChange,
  label,
  defaultLabel,
  fonts,
  disabled = false,
}: Omit<FontPickerProps, "monospacedOnly"> & { fonts: string[]; disabled?: boolean }) {
  // It may come from another terminal, or be gone from the system.
  const names = value === null || fonts.includes(value) ? fonts : [value, ...fonts];
  return (
    <span className={styles.picker}>
      <select
        className={styles.select}
        value={value ?? ""}
        aria-label={label}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value || null)}
      >
        <option value="">{defaultLabel}</option>
        {names.map((name) => (
          <option key={name}>{name}</option>
        ))}
      </select>
      <svg className={styles.arrow} width="9" height="6" viewBox="0 0 9 6" aria-hidden>
        <path d="M1 1l3.5 3.5L8 1" />
      </svg>
    </span>
  );
}

/** An error in the list of fonts would otherwise take the whole app away. */
class Fallback extends Component<{ content: ReactNode; children: ReactNode }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    return this.state.failed ? this.props.content : this.props.children;
  }
}
