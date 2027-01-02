import { useState } from "react";
import { useEscape } from "../../hooks/useEscape";
import { text } from "../../i18n";
import { hasOverlayTitleBar } from "../../platform";
import { newThemeFrom, type Theme } from "../../theme/themes";
import { AppearanceView } from "../AppearanceView/AppearanceView";
import { TerminalLookView } from "../TerminalLookView/TerminalLookView";
import { ThemeEditorView } from "../ThemeEditorView/ThemeEditorView";
import { SettingsSidebar } from "./SettingsSidebar";
import styles from "./SettingsView.module.css";
import type { SettingsTab } from "./tabs";
import { AgentsTab } from "./tabs/AgentsTab";
import { GeneralTab } from "./tabs/GeneralTab";
import { NotificationsTab } from "./tabs/NotificationsTab";
import { OrchestrationTab } from "./tabs/OrchestrationTab";
import { ProjectsTab } from "./tabs/ProjectsTab";
import { ShortcutsTab } from "./tabs/ShortcutsTab";
import { TimelineTab } from "./tabs/TimelineTab";
import { UsageTab } from "./tabs/UsageTab";
import { WorktreesTab } from "./tabs/WorktreesTab";

/** `isNew` until it is saved for the first time. */
interface Editing {
  theme: Theme;
  isNew: boolean;
}

/** The settings, in tabs. The theme editor takes their place while it is open. */
export function SettingsView({ onClose }: { onClose: () => void }) {
  const [tab, setTab] = useState<SettingsTab>("general");
  const [editing, setEditing] = useState<Editing | null>(null);

  if (editing) {
    return (
      <ThemeEditorView
        key={editing.theme.id}
        theme={editing.theme}
        isNew={editing.isNew}
        onClose={() => setEditing(null)}
      />
    );
  }
  return <Tabs tab={tab} onOpenTab={setTab} onEditTheme={setEditing} onClose={onClose} />;
}

interface TabsProps {
  tab: SettingsTab;
  onOpenTab: (tab: SettingsTab) => void;
  onEditTheme: (editing: Editing) => void;
  onClose: () => void;
}

function Tabs({ tab, onOpenTab, onEditTheme, onClose }: TabsProps) {
  useEscape(onClose);
  return (
    <div className={styles.view} data-overlay={hasOverlayTitleBar || undefined}>
      <div className={styles.titleBar} data-tauri-drag-region />
      <SettingsSidebar tab={tab} onOpenTab={onOpenTab} onClose={onClose} />
      <div className={styles.content}>
        <header className={styles.header}>
          <span>{text.settings}</span>
          <svg width="5" height="8" viewBox="0 0 5 8" aria-hidden>
            <path d="M1 1l3 3-3 3" />
          </svg>
          <span className={styles.current}>{text.settingsTabs[tab]}</span>
          <button
            type="button"
            className={styles.close}
            aria-label={text.close}
            title={text.escToClose}
            onClick={onClose}
          >
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden>
              <path d="M1 1l8 8M9 1L1 9" />
            </svg>
          </button>
        </header>
        {/* Each tab starts from the top. */}
        <main key={tab} className={styles.main}>
          <CurrentTab tab={tab} onOpenTab={onOpenTab} onEditTheme={onEditTheme} />
        </main>
      </div>
    </div>
  );
}

function CurrentTab({ tab, onOpenTab, onEditTheme }: Omit<TabsProps, "onClose">) {
  switch (tab) {
    case "general":
      return <GeneralTab />;
    case "appearance":
      return (
        <AppearanceView
          onCreateTheme={(base) => onEditTheme({ theme: newThemeFrom(base), isNew: true })}
          onEditTheme={(theme) => onEditTheme({ theme, isNew: false })}
        />
      );
    case "notifications":
      return <NotificationsTab />;
    case "shortcuts":
      return <ShortcutsTab />;
    case "agents":
      return <AgentsTab onOpenUsage={() => onOpenTab("usage")} />;
    case "orchestration":
      return <OrchestrationTab />;
    case "projects":
      return <ProjectsTab />;
    case "worktrees":
      return <WorktreesTab />;
    case "timeline":
      return <TimelineTab />;
    case "terminal":
      return <TerminalLookView />;
    case "usage":
      return <UsageTab />;
  }
}
