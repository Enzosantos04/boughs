import type { ReactNode } from "react";
import logo from "../../assets/logo.svg";
import { hasOverlayTitleBar } from "../../platform";
import styles from "./TopBar.module.css";

/** Doubles as the window's title bar on macOS, so its empty areas drag the window. */
export function TopBar({ children }: { children?: ReactNode }) {
  return (
    <header
      className={styles.bar}
      data-overlay={hasOverlayTitleBar || undefined}
      data-tauri-drag-region
    >
      <img className={styles.logo} src={logo} alt="" />
      <strong className={styles.name}>Boughs</strong>
      {children}
    </header>
  );
}
