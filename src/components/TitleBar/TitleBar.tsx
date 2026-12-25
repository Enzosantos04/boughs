import { SettingsButton } from "../SettingsButton/SettingsButton";
import styles from "./TitleBar.module.css";

/** For screens with the logo in the content. Doubles as the window's title bar on macOS. */
export function TitleBar() {
  return (
    <div className={styles.bar} data-tauri-drag-region>
      <SettingsButton />
    </div>
  );
}
