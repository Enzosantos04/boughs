import { useLayoutEffect } from "react";
import { terminalOptions, terminalVariables } from "../components/Terminal/options";
import { setTerminalOptions } from "../components/Terminal/terminals";
import { useSettings } from "./useSettings";
import { useCurrentTheme } from "./useThemes";

/** Dresses every terminal, the ones that come later too. Used once, by the app. */
export function useTerminalLook() {
  const { terminal: look } = useSettings();
  const theme = useCurrentTheme();

  useLayoutEffect(() => {
    const { style } = document.documentElement;
    for (const [name, value] of Object.entries(terminalVariables(look, theme))) {
      style.setProperty(name, value);
    }
    // After the padding, which changes how much text fits.
    setTerminalOptions(terminalOptions(look, theme));
  }, [look, theme]);
}
