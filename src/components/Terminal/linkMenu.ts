import type { Terminal as Xterm } from "@xterm/xterm";
import { isOpenClick } from "../../platform";
import { provideLinks, type PathLink } from "./links";
import type { TerminalInstance } from "./terminals";

/** Moving the mouse over the text should not open a menu at each path. */
const SHOW_DELAY_MS = 350;
/** Time to get to the menu. A program that draws the row again also takes the link away. */
const HIDE_DELAY_MS = 200;
const MODIFIERS = ["Control", "Shift", "Alt", "Meta"];

/** Where the menu goes, in the window. */
export interface LinkBox {
  left: number;
  top: number;
  bottom: number;
}

interface LinkMenuEvents {
  /** `null` to close it. */
  onMenu: (menu: { link: PathLink; box: LinkBox } | null) => void;
  /** Ctrl+Click, or Cmd+Click. `inApp` with Shift too. */
  onOpen: (link: PathLink, inApp: boolean) => void;
}

export interface LinkMenuControls {
  /** The mouse is over the menu. */
  keep: () => void;
  leave: () => void;
  close: () => void;
  stop: () => void;
}

/** Tells when to show the menu of the path under the mouse, and takes the clicks that open it. */
export function watchLinks(
  { xterm, host }: TerminalInstance,
  sessionId: string,
  { onMenu, onOpen }: LinkMenuEvents,
): LinkMenuControls {
  let link: PathLink | null = null;
  let isShown = false;
  let showing: number | undefined;
  let leaving: number | undefined;
  /** The mouse went down on it, so what comes next does not go to the program. */
  let pressed: PathLink | null = null;

  /** The link stays, so that the menu does not come back before the mouse leaves it. */
  function close() {
    clearTimeout(showing);
    if (!isShown) return;
    isShown = false;
    onMenu(null);
  }

  function leave() {
    clearTimeout(leaving);
    leaving = window.setTimeout(() => {
      close();
      link = null;
    }, HIDE_DELAY_MS);
  }

  const stopLinks = provideLinks(xterm, sessionId, {
    onHover: (next) => {
      clearTimeout(leaving);
      const isSame = link?.id === next.id;
      link = next;
      if (isSame) return;
      close();
      showing = window.setTimeout(() => {
        isShown = true;
        onMenu({ link: next, box: boxOf(xterm, next) });
      }, SHOW_DELAY_MS);
    },
    onLeave: leave,
  });

  function onMouseDown(event: MouseEvent) {
    pressed = link && isOpenClick(event) && isOver(xterm, link, event) ? link : null;
    if (pressed) swallow(event);
  }

  function onMouseUp(event: MouseEvent) {
    if (!pressed) return;
    swallow(event);
    if (link?.id !== pressed.id || !isOver(xterm, link, event)) return;
    close();
    onOpen(link, event.shiftKey);
  }

  function onClick(event: MouseEvent) {
    if (pressed) swallow(event);
    pressed = null;
  }

  function onKeyDown(event: KeyboardEvent) {
    if (isShown && event.key === "Escape") {
      swallow(event);
      close();
    } else if (!MODIFIERS.includes(event.key) && host.contains(event.target as Node)) {
      close();
    }
  }

  // Before xterm, which sends every click to the program when it asks for the mouse.
  const capture = { capture: true };
  host.addEventListener("mousedown", onMouseDown, capture);
  host.addEventListener("mouseup", onMouseUp, capture);
  host.addEventListener("click", onClick, capture);
  host.addEventListener("wheel", close, { capture: true, passive: true });
  window.addEventListener("keydown", onKeyDown, capture);
  window.addEventListener("resize", close);
  const resize = xterm.onResize(close);

  return {
    keep: () => clearTimeout(leaving),
    leave,
    close,
    stop: () => {
      close();
      clearTimeout(leaving);
      stopLinks();
      host.removeEventListener("mousedown", onMouseDown, capture);
      host.removeEventListener("mouseup", onMouseUp, capture);
      host.removeEventListener("click", onClick, capture);
      host.removeEventListener("wheel", close, capture);
      window.removeEventListener("keydown", onKeyDown, capture);
      window.removeEventListener("resize", close);
      resize.dispose();
    },
  };
}

function swallow(event: Event) {
  event.preventDefault();
  event.stopImmediatePropagation();
}

function measure(xterm: Xterm) {
  const screen = xterm.element!.querySelector(".xterm-screen")!.getBoundingClientRect();
  return {
    screen,
    cellWidth: screen.width / xterm.cols,
    cellHeight: screen.height / xterm.rows,
    top: xterm.buffer.active.viewportY,
  };
}

function boxOf(xterm: Xterm, { left, firstRow, lastRow }: PathLink): LinkBox {
  const { screen, cellWidth, cellHeight, top } = measure(xterm);
  return {
    left: screen.left + left * cellWidth,
    top: screen.top + (firstRow - top) * cellHeight,
    bottom: screen.top + (lastRow + 1 - top) * cellHeight,
  };
}

/** The link stays for a while after the mouse leaves it, so this has to be checked. */
function isOver(xterm: Xterm, { row, left, right }: PathLink, event: MouseEvent) {
  const { screen, cellWidth, cellHeight, top } = measure(xterm);
  const x = (event.clientX - screen.left) / cellWidth;
  const y = Math.floor((event.clientY - screen.top) / cellHeight) + top;
  return y === row && x >= left && x < right;
}
