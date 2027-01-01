import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Appearance } from "../api/settings";
import { themeVariables, type Theme } from "./themes";

/**
 * Dresses the whole page, and the window behind it, which shows while it is resized.
 * Ends when the window has the color too.
 */
export async function applyLook(theme: Theme, appearance: Appearance) {
  const { style, dataset } = document.documentElement;
  const { colorScheme, ...variables } = themeVariables(theme, appearance.buttonColor);
  style.colorScheme = colorScheme;
  for (const [name, value] of Object.entries(variables)) style.setProperty(name, value);

  // `variables.css` has the sizes of each one.
  dataset.textSize = appearance.textSize;
  dataset.density = appearance.density;
  document.documentElement.toggleAttribute("data-reduce-motion", appearance.reduceMotion);
  if (appearance.font) style.setProperty("--font-ui", fontFamily(appearance.font));
  else style.removeProperty("--font-ui");

  await getCurrentWindow()
    .setBackgroundColor(theme.colors.background)
    .catch((error: unknown) => console.debug("window color:", error));
}

/** With the one of the system for when the font is gone. */
function fontFamily(name: string) {
  // As a CSS string, or a name with quotes could end it.
  const escaped = name.replace(/["\\]/g, "\\$&").replace(/[\n\r\f]/g, " ");
  return `"${escaped}", system-ui, sans-serif`;
}
