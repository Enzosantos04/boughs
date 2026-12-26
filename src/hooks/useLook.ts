import { useLayoutEffect } from "react";
import { themeVariables } from "../theme/themes";
import { useSettings } from "./useSettings";
import { useCurrentTheme } from "./useThemes";

/** Dresses the app in the theme and in the other choices of the user. */
export function useLook() {
  const { appearance } = useSettings();
  const theme = useCurrentTheme();
  const { buttonColor } = appearance;

  useLayoutEffect(() => {
    const { style } = document.documentElement;
    const { colorScheme, ...variables } = themeVariables(theme, buttonColor);
    style.colorScheme = colorScheme;
    for (const [name, value] of Object.entries(variables)) style.setProperty(name, value);
  }, [theme, buttonColor]);
}
