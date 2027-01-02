import type { ReactNode } from "react";
import { errorMessage } from "../../format";
import { useEscape } from "../../hooks/useEscape";
import { text } from "../../i18n";
import { hasOverlayTitleBar } from "../../platform";
import styles from "./SettingsLayout.module.css";

/** The top of a screen that opens from the settings. Escape does the same as the button. */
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

/** What a tab shows: its name and then its sections. */
export function SettingsPage({
  title,
  error,
  children,
}: {
  title: string;
  /** From the last thing the user did in the tab. */
  error?: unknown;
  children: ReactNode;
}) {
  return (
    <div className={styles.page}>
      <h1 className={styles.pageTitle}>{title}</h1>
      {error != null && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      {children}
    </div>
  );
}

/** A group of settings, in a card under its title. */
export function Section({
  title,
  icon,
  aside,
  note,
  isBare = false,
  children,
}: {
  title: string;
  /** Goes before the title. */
  icon?: ReactNode;
  /** Goes at the right of the title. */
  aside?: ReactNode;
  /** Goes under the card. */
  note?: ReactNode;
  /** Without the card. */
  isBare?: boolean;
  children: ReactNode;
}) {
  return (
    <section className={styles.section}>
      <div className={styles.top}>
        {icon}
        <h2 className={styles.heading}>{title}</h2>
        {aside && <div className={styles.aside}>{aside}</div>}
      </div>
      {isBare ? children : <div className={styles.card}>{children}</div>}
      {note && <p className={styles.note}>{note}</p>}
    </section>
  );
}

export function Row({
  label,
  hint,
  icon,
  isPath = false,
  failed = false,
  children,
}: {
  label: string;
  hint?: string | null;
  /** Goes in a small box before the label. */
  icon?: ReactNode;
  /** The hint is a path. */
  isPath?: boolean;
  /** The hint is an error. */
  failed?: boolean;
  /** The control, at the right. */
  children?: ReactNode;
}) {
  return (
    <div className={styles.row} data-hint={hint !== undefined || undefined}>
      {icon && <span className={styles.rowIcon}>{icon}</span>}
      <div className={styles.label}>
        {label}
        {hint !== undefined && (
          <p
            className={styles.hint}
            data-path={isPath || undefined}
            data-failed={failed || undefined}
            title={isPath ? (hint ?? undefined) : undefined}
          >
            {hint}
          </p>
        )}
      </div>
      {children}
    </div>
  );
}

/** Says that something is there, with a check mark. */
export function Found({ children }: { children: ReactNode }) {
  return (
    <span className={styles.found}>
      <svg width="11" height="11" viewBox="0 0 11 11" aria-hidden>
        <path d="M1 6l3 3 6-7" />
      </svg>
      {children}
    </span>
  );
}
