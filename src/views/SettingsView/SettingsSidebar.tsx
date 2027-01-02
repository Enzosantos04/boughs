import { useState, type KeyboardEvent } from "react";
import { SettingIcon } from "../../components/SettingIcon/SettingIcon";
import { useNow } from "../../hooks/useNow";
import { useUsage } from "../../hooks/useUsage";
import { text } from "../../i18n";
import styles from "./SettingsSidebar.module.css";
import { findTabs, TAB_GROUPS, type SettingsTab } from "./tabs";

interface SettingsSidebarProps {
  tab: SettingsTab;
  onOpenTab: (tab: SettingsTab) => void;
  onClose: () => void;
}

export function SettingsSidebar({ tab, onOpenTab, onClose }: SettingsSidebarProps) {
  const [query, setQuery] = useState("");
  const found = query.trim() ? findTabs(query) : null;

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === "Escape" && query) {
      // Closes only the search.
      event.preventDefault();
      setQuery("");
    } else if (event.key === "Enter" && !event.nativeEvent.isComposing && found?.length) {
      onOpenTab(found[0].tab);
      setQuery("");
    }
  }

  const item = (id: SettingsTab, term: string | null = null) => (
    <li key={id}>
      <button
        type="button"
        className={styles.tab}
        aria-current={id === tab ? "page" : undefined}
        onClick={() => {
          onOpenTab(id);
          setQuery("");
        }}
      >
        <SettingIcon name={id} />
        <span className={styles.name}>
          {text.settingsTabs[id]}
          {term && <span className={styles.term}>{term}</span>}
        </span>
        {id === "usage" && !term && <UsedPercent />}
      </button>
    </li>
  );

  return (
    <div className={styles.sidebar}>
      <button type="button" className={styles.back} onClick={onClose}>
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
          <path d="M11 6H1M5.5 1.5L1 6l4.5 4.5" />
        </svg>
        {text.backToApp}
      </button>
      <label className={styles.search}>
        <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
          <circle cx="5" cy="5" r="4" />
          <path d="M8 8l3 3" />
        </svg>
        <input
          value={query}
          placeholder={text.searchSettings}
          aria-label={text.searchSettings}
          spellCheck={false}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={onKeyDown}
        />
      </label>
      <nav className={styles.tabs} aria-label={text.settings}>
        {found ? (
          <ul>{found.map(({ tab: id, term }) => item(id, term))}</ul>
        ) : (
          TAB_GROUPS.map(({ name, tabs }) => (
            <div key={name} className={styles.group}>
              {name && <h2 className={styles.groupName}>{text.settingsGroups[name]}</h2>}
              <ul>{tabs.map((id) => item(id))}</ul>
            </div>
          ))
        )}
        {found?.length === 0 && (
          <p role="status" className={styles.nothing}>
            {text.noSettingsFound}
          </p>
        )}
      </nav>
      {!found && <ul className={styles.bottom}>{item("usage")}</ul>}
    </div>
  );
}

/** Of the shortest limit of Claude, which is the first to run out. */
function UsedPercent() {
  const { claude } = useUsage(useNow());
  if (claude.length === 0) return null;
  const { usedPercent } = claude.reduce((a, b) => (b.minutes < a.minutes ? b : a));
  return <span className={styles.percent}>{Math.round(usedPercent)}%</span>;
}
