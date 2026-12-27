import { isWindows } from "../../../platform";

/** The key that makes Claude Code read an image from the clipboard: Alt+V or Ctrl+V. */
const PASTE_IMAGE = isWindows ? "\x1bv" : "\x16";

/**
 * On Windows, xterm would send Ctrl+V to the program, but Claude Code pastes images
 * with Alt+V there. Leaving it to the browser pastes, as in other Windows terminals.
 */
export function isPasteKey(event: KeyboardEvent) {
  const onlyCtrl = event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey;
  return isWindows && onlyCtrl && event.key.toLowerCase() === "v";
}

/** xterm only pastes text. Claude Code reads the image by itself. */
export function pasteImages(host: HTMLElement, send: (data: string) => void) {
  const onPaste = (event: ClipboardEvent) => {
    if (!event.clipboardData || !hasOnlyImage(event.clipboardData)) return;
    event.preventDefault();
    event.stopPropagation();
    send(PASTE_IMAGE);
  };
  // Before xterm, which listens inside the host.
  host.addEventListener("paste", onPaste, { capture: true });
}

function hasOnlyImage(data: DataTransfer) {
  if (data.getData("text/plain")) return false;
  // Ctrl+Shift+V asks for text only, so an image looks like an empty clipboard.
  if (!data.types.length) return true;
  return Array.from(data.items).some(({ type }) => type.startsWith("image/"));
}
