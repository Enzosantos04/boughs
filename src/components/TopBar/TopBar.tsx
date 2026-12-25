import type { ReactNode } from "react";
import logo from "../../assets/logo.svg";
import { text } from "../../i18n";
import { hasOverlayTitleBar, shortcutLabels } from "../../platform";
import { SettingsButton } from "../SettingsButton/SettingsButton";
import styles from "./TopBar.module.css";

/** Doubles as the window's title bar on macOS, so its empty areas drag the window. */
export function TopBar({ onHome, children }: { onHome?: () => void; children?: ReactNode }) {
  const brand = (
    <>
      <img className={styles.logo} src={logo} alt="" />
      <strong className={styles.name}>Boughs</strong>
    </>
  );
  return (
    <header
      className={styles.bar}
      data-overlay={hasOverlayTitleBar || undefined}
      data-tauri-drag-region
    >
      {onHome ? (
        <button
          type="button"
          className={styles.home}
          title={`${text.allProjects} ${shortcutLabels.up}`}
          onClick={onHome}
        >
          {brand}
        </button>
      ) : (
        brand
      )}
      {/* Tells it apart from the installed app. */}
      {import.meta.env.DEV && <span className={styles.dev}>dev</span>}
      {children}
      <SettingsButton />
    </header>
  );
}
