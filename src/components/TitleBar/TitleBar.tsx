import { hasOverlayTitleBar } from "../../platform";
import styles from "./TitleBar.module.css";

/** Room for the macOS window buttons, on screens with the logo in the content. Drags the window. */
export function TitleBar() {
  return (
    <div
      className={styles.bar}
      data-overlay={hasOverlayTitleBar || undefined}
      data-tauri-drag-region
    />
  );
}
