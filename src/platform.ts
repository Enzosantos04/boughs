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

export const shortcutLabels = isMac
  ? { newSession: "⌘N", openFolder: "⌘O", up: "⌘↑", settings: "⌘," }
  : { newSession: "Ctrl+Shift+N", openFolder: "Ctrl+Shift+O", up: "Ctrl+Shift+↑", settings: "Ctrl+Shift+," };
