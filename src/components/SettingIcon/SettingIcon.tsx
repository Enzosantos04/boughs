import type { ReactNode } from "react";
import styles from "./SettingIcon.module.css";

const ICONS = {
  general: (
    <>
      <path d="M1 4.5h7M13 4.5h2M1 11.5h2M8 11.5h7" />
      <circle cx="10.5" cy="4.5" r="2" />
      <circle cx="5.5" cy="11.5" r="2" />
    </>
  ),
  appearance: (
    <>
      <circle cx="8" cy="8" r="6.4" />
      <path d="M8 1.6a6.4 6.4 0 0 1 0 12.8z" fill="currentColor" />
    </>
  ),
  notifications: (
    <path d="M3.5 11.5h9Q11 10 11 7q0-4.5-3-4.5T5 7q0 3-1.5 4.5zM7 14h2" />
  ),
  shortcuts: (
    <>
      <rect x="1.6" y="4" width="12.8" height="8.5" rx="2" />
      <path d="M4 6.5h.5M8 6.5h.5M11.5 6.5h.5M5.5 10h5" />
    </>
  ),
  agents: (
    <>
      <rect x="2.6" y="5.6" width="10.8" height="8" rx="2.5" />
      <path d="M8 5.5v-3M6 9v1M10 9v1" />
    </>
  ),
  orchestration: (
    <>
      <circle cx="8" cy="3.5" r="1.7" />
      <circle cx="3.4" cy="12.5" r="1.7" />
      <circle cx="12.6" cy="12.5" r="1.7" />
      <path d="M8 5.5V8M3.5 10.5V8h9v2.5" />
    </>
  ),
  projects: (
    <path d="M1.5 12.5v-9q0-1 1-1H6l1.5 2h6q1 0 1 1v7q0 1-1 1h-11q-1 0-1-1z" />
  ),
  worktrees: (
    <>
      <circle cx="4" cy="3.5" r="1.5" />
      <circle cx="4" cy="12.5" r="1.5" />
      <circle cx="12" cy="5.5" r="1.5" />
      <path d="M4 5.3v5.4M12 7.3Q12 10 9 10q-4 0-4.5 1" />
    </>
  ),
  timeline: (
    <>
      <path d="M1 13h14M4 13V6.5q0-3 3-3h4" />
      <circle cx="13" cy="3.5" r="1.4" fill="currentColor" />
    </>
  ),
  terminal: (
    <>
      <rect x="1.6" y="2.6" width="12.8" height="10.8" rx="2.5" />
      <path d="M4.5 6l2 2-2 2M8.5 10h3" />
    </>
  ),
  usage: <path d="M2.6 12.5a6.6 6.6 0 1 1 10.8 0M8 9l3-3.5" />,
  account: (
    <>
      <circle cx="8" cy="5" r="2.7" />
      <path d="M2.5 14q0-4.5 5.5-4.5t5.5 4.5" />
    </>
  ),
} satisfies Record<string, ReactNode>;

export type SettingIconName = keyof typeof ICONS;

/** Of a tab of the settings, or of what one of their rows is about. */
export function SettingIcon({ name }: { name: SettingIconName }) {
  return (
    <svg className={styles.icon} width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      {ICONS[name]}
    </svg>
  );
}
