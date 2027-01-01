import { useEffect, useEffectEvent, useRef, useState } from "react";
import type { PathLink } from "../components/Terminal/links";
import { watchLinks, type LinkBox, type LinkMenuControls } from "../components/Terminal/linkMenu";
import type { TerminalInstance } from "../components/Terminal/terminals";

/** Turns the paths in the terminal into links while it is on screen. */
export function useTerminalLinks(
  terminal: TerminalInstance,
  sessionId: string,
  onOpen: (link: PathLink, inApp: boolean) => void,
) {
  const [menu, setMenu] = useState<{ link: PathLink; box: LinkBox } | null>(null);
  const controls = useRef<LinkMenuControls>(null);
  const open = useEffectEvent(onOpen);

  useEffect(() => {
    const watching = watchLinks(terminal, sessionId, {
      onMenu: setMenu,
      onOpen: (link, inApp) => open(link, inApp),
    });
    controls.current = watching;
    return watching.stop;
  }, [terminal, sessionId]);

  return {
    menu,
    keepMenu: () => controls.current?.keep(),
    leaveMenu: () => controls.current?.leave(),
    closeMenu: () => controls.current?.close(),
  };
}
