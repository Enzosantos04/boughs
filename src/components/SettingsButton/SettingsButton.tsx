import { useSettingsScreen } from "../../context/SettingsContext";
import { text } from "../../i18n";
import { shortcutLabels } from "../../platform";
import styles from "./SettingsButton.module.css";

export function SettingsButton() {
  const { openSettings } = useSettingsScreen();
  return (
    <button
      type="button"
      className={styles.button}
      aria-label={text.settings}
      title={`${text.settings} ${shortcutLabels.settings}`}
      onClick={openSettings}
    >
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
        <path d="M12.46 6.53l1.91.17v2.6l-1.91.17-.26.65 1.22 1.46-1.84 1.84-1.46-1.22-.65.26-.17 1.91H6.7l-.17-1.91-.65-.26-1.46 1.22-1.84-1.84 1.22-1.46-.26-.65-1.91-.17V6.7l1.91-.17.26-.65-1.22-1.46 1.84-1.84 1.46 1.22.65-.26.17-1.91h2.6l.17 1.91.65.26 1.46-1.22 1.84 1.84-1.22 1.46z" />
        <circle cx="8" cy="8" r="2" />
      </svg>
    </button>
  );
}
