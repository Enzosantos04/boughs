import type { ITerminalOptions } from "@xterm/xterm";
import type { TerminalColors, TerminalLook } from "../../api/settings";
import { contrast, mix, READABLE } from "../../theme/color";
import { terminalColors, themeVariables, type Theme } from "../../theme/themes";

/** The ones the terminal shows, from the theme or its own. */
export function lookColors(look: TerminalLook, theme: Theme): TerminalColors {
  return look.ownColors && look.colors ? look.colors : terminalColors(theme);
}

/**
 * Already mixed with the background of the app. xterm only gets opaque colors: with
 * `allowTransparency` it would have to be opened again, and measure the contrast wrong.
 */
function background(look: TerminalLook, theme: Theme) {
  return mix(theme.colors.background, lookColors(look, theme).background, look.backgroundOpacity);
}

/** What xterm needs to know about the look. */
export function terminalOptions(look: TerminalLook, theme: Theme): ITerminalOptions {
  const { foreground, cursor, ansi } = lookColors(look, theme);
  const under = background(look, theme);
  const defaultFont = getComputedStyle(document.documentElement).getPropertyValue("--font-mono");
  const [black, red, green, yellow, blue, magenta, cyan, white, ...bright] = ansi;
  return {
    // The font may be gone, or not have every character.
    fontFamily: look.font ? `${JSON.stringify(look.font)}, ${defaultFont}` : defaultFont,
    fontSize: look.fontSize,
    lineHeight: look.lineHeight,
    drawBoldTextInBrightColors: look.brightBold,
    minimumContrastRatio: look.minimumContrast ? 4.5 : 1,
    cursorStyle: look.cursor,
    cursorBlink: look.cursorBlink,
    theme: {
      background: under,
      foreground,
      cursor,
      // The letter under the cursor.
      cursorAccent: under,
      selectionBackground: look.ownColors
        ? mix(under, foreground, 0.2)
        : themeVariables(theme)["--color-selection"],
      black,
      red,
      green,
      yellow,
      blue,
      magenta,
      cyan,
      white,
      brightBlack: bright[0],
      brightRed: bright[1],
      brightGreen: bright[2],
      brightYellow: bright[3],
      brightBlue: bright[4],
      brightMagenta: bright[5],
      brightCyan: bright[6],
      brightWhite: bright[7],
    },
  };
}

/** The CSS variables of what goes around the text. */
export function terminalVariables(look: TerminalLook, theme: Theme): Record<`--${string}`, string> {
  const under = background(look, theme);
  const { text, textMuted, removed, terminal, border } = theme.colors;
  // What is around the terminal has the texts of the theme. If they get lost in its
  // background, such as a light one in a dark app, that part stays in the theme.
  const blends = [text, textMuted, removed].every((color) => contrast(color, under) >= READABLE);
  return {
    "--terminal-background": under,
    "--terminal-frame": blends ? under : terminal,
    "--terminal-edge": blends ? themeVariables(theme)["--color-grid"] : border,
    "--terminal-padding": `${look.padding}px`,
  };
}
