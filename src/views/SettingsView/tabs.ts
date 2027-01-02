import type { SettingIconName } from "../../components/SettingIcon/SettingIcon";
import { text } from "../../i18n";

/** Each one has an icon with the same name. */
export type SettingsTab = Exclude<SettingIconName, "account">;

/** In the order of the sidebar. The usage goes apart, at the bottom. */
export const TAB_GROUPS: { name: keyof typeof text.settingsGroups | null; tabs: SettingsTab[] }[] = [
  { name: null, tabs: ["general", "appearance", "notifications", "shortcuts"] },
  { name: "agents", tabs: ["agents", "orchestration"] },
  { name: "work", tabs: ["projects", "worktrees", "timeline", "terminal"] },
];

/** What the search finds in each tab, besides its name. */
function termsOf(tab: SettingsTab): string[] {
  switch (tab) {
    case "general":
      return [text.updates, text.appLanguage, text.whereToWork];
    case "appearance":
      return [
        text.theme,
        text.createTheme,
        text.importTheme,
        text.buttonColor,
        text.appFont,
        text.textSize,
        text.density,
        text.reduceMotion,
      ];
    case "notifications":
      return [text.notifyNeedsYou, text.finishedNotices, text.notifyUsage];
    case "shortcuts":
      return [text.newSession, text.openFolder, text.collapseSession, text.terminalPaths];
    case "agents":
      return ["Claude Code", text.claudeAccount, "Codex", "Git"];
    case "orchestration":
      return [text.orchestration, text.orchestrationLevels];
    case "projects":
      return [text.openFolder, text.removeProject];
    case "worktrees":
      return [text.folder, text.diskSpace, text.freeSpace];
    case "timeline":
      return [text.visibleRange, text.lineColors, text.lineWidth];
    case "terminal":
      return [
        text.terminalColorSource,
        text.ansiColors,
        text.importTerminal,
        text.terminalFont,
        text.terminalFontSize,
        text.terminalLineHeight,
        text.brightBold,
        text.minimumContrast,
        text.cursor,
        text.cursorBlink,
        text.terminalPadding,
        text.backgroundOpacity,
      ];
    case "usage":
      return [
        text.tokensAndCost,
        text.whereTokensWent,
        text.boughsSessions,
        text.limitsOf("Claude Code"),
        text.limitsOf("Codex"),
        text.notifyHighUsage,
        text.showUsage,
      ];
  }
}

export interface FoundTab {
  tab: SettingsTab;
  /** The setting that matched. `null` if it was the name of the tab. */
  term: string | null;
}

/** The tabs with what the user wrote, in the order of the sidebar. */
export function findTabs(query: string): FoundTab[] {
  const wanted = simplified(query);
  const tabs: SettingsTab[] = [...TAB_GROUPS.flatMap((group) => group.tabs), "usage"];
  return tabs.flatMap((tab): FoundTab[] => {
    if (simplified(text.settingsTabs[tab]).includes(wanted)) return [{ tab, term: null }];
    const term = termsOf(tab).find((term) => simplified(term).includes(wanted));
    return term === undefined ? [] : [{ tab, term }];
  });
}

/** Without accents, which the user may not write. */
function simplified(words: string) {
  return words.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase();
}
