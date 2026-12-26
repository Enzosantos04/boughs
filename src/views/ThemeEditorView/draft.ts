import type { Appearance } from "../../api/settings";
import { locale } from "../../i18n";
import { BUILT_IN_THEMES } from "../../theme/builtIn";
import { contrast, mix } from "../../theme/color";
import {
  changeColor,
  DEFAULT_THEMES,
  SESSION_COLORS,
  type Theme,
  type ThemeColors,
} from "../../theme/themes";

/** The colors the user chooses. The others follow them. */
export const GROUPS = {
  background: ["background", "surface", "terminal", "border"],
  text: ["text", "textMuted"],
  lines: ["line", "lineEnded"],
  diff: ["added", "removed"],
} as const;
export type ColorName = (typeof GROUPS)[keyof typeof GROUPS][number];

/** The ones that have text on top. */
const UNDER_TEXT: readonly ColorName[] = ["background", "surface", "terminal"];

/** What each of the colors that follow others comes from. */
const FOLLOWERS: [keyof ThemeColors, ColorName[]][] = [
  ["surfaceHover", ["surface", "text"]],
  ["addedBackground", ["background", "added"]],
  ["removedBackground", ["background", "removed"]],
];

export function editColor(draft: Theme, original: Theme, name: ColorName, value: string): Theme {
  const next = changeColor(draft, name, value);
  // Undoing leaves no trace, even in a theme that chose the ones that follow by hand.
  for (const [follower, sources] of FOLLOWERS) {
    if (sources.every((source) => next.colors[source] === original.colors[source])) {
      next.colors[follower] = original.colors[follower];
    }
  }
  if (name !== "line") return next;
  // With a color per session, nothing would show the one the user chose.
  return { ...next, lineColors: value === original.colors.line ? original.lineColors : "single" };
}

export function isSameTheme(first: Theme, second: Theme) {
  return (
    first.name === second.name &&
    first.lineColors === second.lineColors &&
    (Object.keys(first.colors) as (keyof ThemeColors)[]).every(
      (name) => first.colors[name] === second.colors[name],
    )
  );
}

/** `undefined` if the user deleted it. */
export function findBase({ basedOn }: Theme, own: Theme[]) {
  return [...BUILT_IN_THEMES, ...own].find(({ id }) => id === basedOn);
}

/** The colors of the sessions for a line, and a touch of each one for the rest. */
export function suggestionsFor({ colors }: Theme, name: ColorName) {
  const sessionColors = SESSION_COLORS.map((color) => colors[color]);
  if (name === "line") return sessionColors;
  const amount = name === "added" || name === "removed" ? 0.25 : 0.12;
  return sessionColors.map((color) => mix(colors[name], color, amount));
}

/** The contrast that matters for a color, and with what. */
export function contrastOf({ colors }: Theme, name: ColorName) {
  const isUnderText = UNDER_TEXT.includes(name);
  const other = isUnderText ? colors.text : colors.background;
  return { ratio: contrast(colors[name], other), isUnderText };
}

/** Rounds down, so that 4.46 does not look like enough. */
export function formatRatio(ratio: number) {
  const rounded = Math.floor(ratio * 10) / 10;
  const digits = { minimumFractionDigits: 1, maximumFractionDigits: 1 };
  return `${rounded.toLocaleString(locale, digits)}:1`;
}

/** Stops using the theme. */
export function withoutTheme(appearance: Appearance, id: string): Appearance {
  const { lightTheme, darkTheme } = appearance;
  return {
    ...appearance,
    lightTheme: lightTheme === id ? DEFAULT_THEMES.light : lightTheme,
    darkTheme: darkTheme === id ? DEFAULT_THEMES.dark : darkTheme,
  };
}

/** Uses the theme when the look is of its kind, and only then: the kind may have changed. */
export function withTheme(appearance: Appearance, { id, kind }: Theme): Appearance {
  return { ...withoutTheme(appearance, id), [kind === "light" ? "lightTheme" : "darkTheme"]: id };
}
