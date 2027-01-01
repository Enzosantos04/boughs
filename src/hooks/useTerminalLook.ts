import { useLayoutEffect } from "react";
import type { TerminalLook } from "../api/settings";
import { terminalOptions, terminalVariables } from "../components/Terminal/options";
import { setTerminalOptions } from "../components/Terminal/terminals";
import type { Theme } from "../theme/themes";

/** Dresses every terminal, the ones that come later too. Used once, by the app. */
export function useTerminalLook(theme: Theme, look: TerminalLook) {
  useLayoutEffect(() => {
    const { style } = document.documentElement;
    for (const [name, value] of Object.entries(terminalVariables(look, theme))) {
      style.setProperty(name, value);
    }
    // After the padding, which changes how much text fits.
    setTerminalOptions(terminalOptions(look, theme));
  }, [look, theme]);
}
