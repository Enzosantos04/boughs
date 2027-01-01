import { createContext, use, type ReactNode } from "react";
import { useLook } from "../hooks/useLook";
import { useSettings } from "../hooks/useSettings";
import { useTerminalLook } from "../hooks/useTerminalLook";
import { useOwnThemes, useSystemIsDark } from "../hooks/useThemes";
import { currentTheme, type Theme } from "../theme/themes";

const ThemeContext = createContext<Theme | null>(null);

/**
 * Finds the theme in use, once for everyone, and dresses the app in it. It keeps
 * no copy: the choice is in the settings, and the themes of the user in Rust.
 *
 * The colors go in CSS variables, so only who needs them in JavaScript calls
 * `useTheme` and renders again when the theme changes.
 */
export function ThemeProvider({ children }: { children: ReactNode }) {
  const { appearance, terminal } = useSettings();
  const theme = currentTheme(appearance, useSystemIsDark(), useOwnThemes());
  useLook(theme, appearance);
  useTerminalLook(theme, terminal);
  return <ThemeContext value={theme}>{children}</ThemeContext>;
}

export function useTheme() {
  const theme = use(ThemeContext);
  if (!theme) throw new Error("useTheme must be used within ThemeProvider");
  return theme;
}
