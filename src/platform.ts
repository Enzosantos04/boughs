const isMac = navigator.userAgent.includes("Mac");
export const isWindows = navigator.userAgent.includes("Windows");

/** On macOS the window buttons sit on top of our own top bar. */
export const hasOverlayTitleBar = isMac;

/** Elsewhere, Ctrl alone belongs to the terminal. */
export function isShortcut(event: KeyboardEvent, key: string) {
  const modifiers = isMac
    ? event.metaKey && !event.ctrlKey && !event.shiftKey
    : event.ctrlKey && event.shiftKey && !event.metaKey;
  return modifiers && !event.altKey && event.key.toLowerCase() === key.toLowerCase();
}

/** Click that opens a path of the terminal. With Shift too, it opens in another app. */
export function isOpenClick(event: MouseEvent) {
  const modifiers = isMac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
  return modifiers && !event.altKey && event.button === 0;
}

/** What goes before "click" to open a path. */
export const openClickLabels = isMac
  ? { here: "⌘", app: "⇧⌘" }
  : { here: "Ctrl+", app: "Ctrl+Shift+" };

/** The app that shows folders. */
export const fileManager = isMac
  ? "finder"
  : navigator.userAgent.includes("Windows")
    ? "explorer"
    : "other";

export const shortcutLabels = isMac
  ? {
      newSession: "⌘N",
      startSession: "⌘↩",
      openFolder: "⌘O",
      moveProject: "⌥+↑/↓",
      removeProject: "fn+⌦",
      up: "⌘↑",
      settings: "⌘,",
    }
  : {
      newSession: "Ctrl+Shift+N",
      startSession: "Ctrl+Enter",
      openFolder: "Ctrl+Shift+O",
      moveProject: "Alt+↑/↓",
      removeProject: "Delete",
      up: "Ctrl+Shift+↑",
      settings: "Ctrl+Shift+,",
    };
