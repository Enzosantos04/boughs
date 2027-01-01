import type { ReactNode } from "react";
import { useEscape } from "../../hooks/useEscape";
import { text } from "../../i18n";
import { hasOverlayTitleBar } from "../../platform";
import styles from "./SettingsLayout.module.css";

/** The top of a settings screen. Escape does the same as the button. */
export function SettingsHeader({
  title,
  hint,
  onBack,
  children,
}: {
  title: ReactNode;
  hint?: string;
  onBack: () => void;
  /** Goes in the right, in place of the hint. */
  children?: ReactNode;
}) {
  useEscape(onBack);
  return (
    <header
      className={styles.bar}
      data-overlay={hasOverlayTitleBar || undefined}
      data-tauri-drag-region
    >
      <button type="button" className={styles.back} aria-label={text.back} onClick={onBack}>
        <svg width="8" height="12" viewBox="0 0 8 12" aria-hidden>
          <path d="M6.5 1l-5 5 5 5" />
        </svg>
      </button>
      {typeof title === "string" ? <h1 className={styles.title}>{title}</h1> : title}
      {children ?? <span className={styles.close}>{hint}</span>}
    </header>
  );
}

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.section}>
      <h2 className={styles.heading}>{title}</h2>
      {children}
    </section>
  );
}

export function Row({
  label,
  hint,
  isHintBelow = false,
  isPath = false,
  failed = false,
  children,
}: {
  label: string;
  hint?: string | null;
  /** Under the control too, with the whole width. */
  isHintBelow?: boolean;
  isPath?: boolean;
  failed?: boolean;
  children?: ReactNode;
}) {
  const details = hint !== undefined && (
    <p
      className={styles.hint}
      data-path={isPath || undefined}
      data-failed={failed || undefined}
      title={isPath ? (hint ?? undefined) : undefined}
    >
      {hint}
    </p>
  );
  return (
    <div
      className={styles.row}
      data-hint={hint !== undefined || undefined}
      data-hint-below={isHintBelow || undefined}
    >
      <div className={styles.label}>
        {label}
        {!isHintBelow && details}
      </div>
      {children}
      {isHintBelow && details}
    </div>
  );
}
