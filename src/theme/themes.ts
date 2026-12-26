import type { Appearance, ButtonColor, LineColors, TerminalColors } from "../api/settings";
import { text } from "../i18n";
import { BUILT_IN_THEMES } from "./builtIn";
import { contrast, mix, withAlpha } from "./color";

/** Every color is `#rrggbb`. */
export interface ThemeColors {
  /** Of the window. */
  background: string;
  /** Of panels and buttons. */
  surface: string;
  surfaceHover: string;
  terminal: string;
  border: string;
  text: string;
  textMuted: string;
  /** Of a session at work, when they all have the same color. */
  line: string;
  /** Of a session that has ended. */
  lineEnded: string;
  added: string;
  addedBackground: string;
  /** Also for what failed. */
  removed: string;
  removedBackground: string;
  pink: string;
  blue: string;
  green: string;
  purple: string;
  orange: string;
}

/** Also the format of the files that the user exports. */
export interface Theme {
  id: string;
  /** `null` in the ones that come with the app: their names change with the language. */
  name: string | null;
  /** ID of the theme it started from. `null` in the ones that come with the app. */
  basedOn: string | null;
  kind: "light" | "dark";
  /** What "from the theme" means for the color of the lines. */
  lineColors: "single" | "perSession";
  colors: ThemeColors;
}

export const DEFAULT_THEMES = { light: "boughs-light", dark: "boughs" } as const;

/** In the order the sessions of a project get them. */
export const SESSION_COLORS = ["orange", "pink", "blue", "green", "purple"] as const;
export type SessionColor = (typeof SESSION_COLORS)[number];

export function isBuiltIn(theme: Theme) {
  return theme.name === null;
}

export function themeName(theme: Theme) {
  return theme.name ?? text.themeNames[theme.id] ?? theme.id;
}

/** The theme may be gone, if the user deleted it. */
export function findTheme(id: string, kind: "light" | "dark", own: Theme[]): Theme {
  const themes = [...BUILT_IN_THEMES, ...own];
  return (
    themes.find((theme) => theme.id === id) ??
    themes.find((theme) => theme.id === DEFAULT_THEMES[kind])!
  );
}

/** The one in use, given what the system asks for. */
export function currentTheme(appearance: Appearance, systemIsDark: boolean, own: Theme[]) {
  const { mode, lightTheme, darkTheme } = appearance;
  const isDark = mode === "system" ? systemIsDark : mode === "dark";
  return isDark ? findTheme(darkTheme, "dark", own) : findTheme(lightTheme, "light", own);
}

/** A theme of the user that still looks like `base`. */
export function newThemeFrom(base: Theme): Theme {
  return {
    ...base,
    id: crypto.randomUUID(),
    name: text.newTheme,
    basedOn: base.id,
    colors: { ...base.colors },
  };
}

/** The colors the user does not choose follow the ones they do. */
export function changeColor(theme: Theme, name: keyof ThemeColors, value: string): Theme {
  const colors = { ...theme.colors, [name]: value };
  const { background, surface, text: foreground, added, removed } = colors;
  if (name === "surface" || name === "text") colors.surfaceHover = mix(surface, foreground, 0.07);
  if (name === "background" || name === "added") {
    colors.addedBackground = mix(background, added, 0.1);
  }
  if (name === "background" || name === "removed") {
    colors.removedBackground = mix(background, removed, 0.1);
  }
  // Black text on a light window, and the other way around.
  const kind = contrast(background, "#000000") > contrast(background, "#ffffff") ? "light" : "dark";
  return { ...theme, kind, colors };
}

const CLAUDE_ORANGE = "#d97757";
/** Under this, an icon gets lost in the background. */
const VISIBLE = 2.5;

/**
 * The CSS variables of a theme, for the `style` of an element. What is inside it
 * takes the look of the theme, so a preview needs nothing else.
 */
export function themeVariables(
  { colors, kind }: Theme,
  buttonColor: ButtonColor = "theme",
): Record<`--${string}`, string> & { colorScheme: "light" | "dark" } {
  const { background, text: foreground } = colors;
  const button = buttonColor === "theme" ? foreground : colors[buttonColor];
  const onButton =
    contrast(button, background) >= contrast(button, foreground) ? background : foreground;
  const accent = kind === "dark" ? "#ffffff" : "#000000";
  return {
    colorScheme: kind,
    "--color-bg": background,
    "--color-terminal": colors.terminal,
    "--color-surface": colors.surface,
    "--color-surface-hover": colors.surfaceHover,
    "--color-border": colors.border,
    "--color-text": foreground,
    "--color-text-muted": colors.textMuted,
    "--color-accent": accent,
    "--color-on-accent": background,
    "--color-danger": colors.removed,
    "--color-added": colors.added,
    "--color-added-bg": colors.addedBackground,
    "--color-removed-bg": colors.removedBackground,
    "--color-selection": mix(background, foreground, 0.2),
    "--color-grid": mix(background, foreground, 0.05),
    "--color-now": mix(background, foreground, 0.43),
    "--color-line": mix(background, colors.line, 0.55),
    "--color-line-ended": mix(background, colors.lineEnded, 0.53),
    "--color-line-failed": colors.removed,
    "--color-working": colors.line,
    "--color-loop": mix(background, foreground, 0.41),
    "--color-loop-working": mix(background, foreground, 0.53),
    "--color-button": button,
    "--color-button-hover": buttonColor === "theme" ? accent : mix(button, accent, 0.15),
    "--color-on-button": onButton,
    "--color-on-button-muted": mix(button, onButton, 0.57),
    "--color-hover": withAlpha(foreground, 0.04),
    "--color-active": withAlpha(foreground, 0.06),
    // Black weighs more on a light window.
    "--color-backdrop": withAlpha("#000000", kind === "dark" ? 0.5 : 0.3),
    "--color-shadow": withAlpha("#000000", kind === "dark" ? 0.5 : 0.2),
    "--color-claude": contrast(CLAUDE_ORANGE, background) >= VISIBLE ? CLAUDE_ORANGE : foreground,
  };
}

/** Whether each session gets its own color. */
export function hasSessionColors(theme: Theme, lineColors: LineColors) {
  return (lineColors === "theme" ? theme.lineColors : lineColors) === "perSession";
}

/** Over `themeVariables`, for the lines of one session. `index` counts the sessions of the project. */
export function sessionVariables({ colors }: Theme, index: number): Record<`--${string}`, string> {
  const color = colors[SESSION_COLORS[index % SESSION_COLORS.length]];
  return {
    "--color-working": color,
    "--color-line": mix(colors.background, color, 0.55),
  };
}

/** The ones xterm uses if nobody chooses others. */
const XTERM_COLORS = [
  "#2e3436",
  "#cc0000",
  "#4e9a06",
  "#c4a000",
  "#3465a4",
  "#75507b",
  "#06989a",
  "#d3d7cf",
  "#555753",
  "#ef2929",
  "#8ae234",
  "#fce94f",
  "#729fcf",
  "#ad7fa8",
  "#34e2e2",
  "#eeeeec",
];

/** The terminal in the colors of a theme. */
export function terminalColors({ id, kind, colors }: Theme): TerminalColors {
  const { terminal, text: foreground, removed, added, orange, blue, purple, green } = colors;
  const accent = kind === "dark" ? "#ffffff" : "#000000";
  const base = { background: terminal, foreground, cursor: accent };
  if (id === DEFAULT_THEMES.dark) return { ...base, ansi: XTERM_COLORS };

  const [black, white] =
    kind === "dark"
      ? [colors.surfaceHover, mix(terminal, foreground, 0.85)]
      : [foreground, colors.border];
  const normal = [black, removed, added, orange, blue, purple, mix(green, blue, 0.4), white];
  const bright = normal.map((color) => mix(color, foreground, 0.3));
  bright[0] = mix(terminal, foreground, 0.45);
  bright[7] = kind === "dark" ? accent : colors.surface;
  return { ...base, ansi: [...normal, ...bright] };
}
