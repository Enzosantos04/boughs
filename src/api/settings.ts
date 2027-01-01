import { invoke } from "@tauri-apps/api/core";

export type Language = "english" | "portuguese";
export type TimelineRange = "twoHours" | "eightHours" | "oneDay";
/** `allDone` is once, for a session and the ones it started. */
export type FinishedNotices = "never" | "allDone" | "eachSubagent";

export type AppearanceMode = "system" | "light" | "dark";
export type LineColors = "theme" | "single" | "perSession";
export type LineWidth = "thin" | "medium" | "thick";
/** One of the session colors of the theme, or `theme` for its text color. */
export type ButtonColor = "theme" | "pink" | "blue" | "green" | "purple" | "orange";
export type TextSize = "smaller" | "standard" | "larger";
export type Density = "compact" | "standard";
export type CursorShape = "block" | "bar" | "underline";

export interface Appearance {
  mode: AppearanceMode;
  /** ID of the theme for when the look is light, built in or made by the user. */
  lightTheme: string;
  darkTheme: string;
  lineColors: LineColors;
  lineWidth: LineWidth;
  buttonColor: ButtonColor;
  /** On top of what the system asks for. */
  reduceMotion: boolean;
  /** `null` for the one of the system. */
  font: string | null;
  textSize: TextSize;
  density: Density;
}

/** Every color is `#rrggbb`. */
export interface TerminalColors {
  background: string;
  foreground: string;
  cursor: string;
  /** The 8 normal colors and then the 8 bright ones, in the ANSI order. */
  ansi: string[];
}

export interface TerminalLook {
  /** Whether it uses `colors` instead of the ones of the theme. */
  ownColors: boolean;
  /** Kept when the user goes back to the ones of the theme. `null` until they first choose. */
  colors: TerminalColors | null;
  /** `null` for the default one. */
  font: string | null;
  fontSize: number;
  lineHeight: number;
  /** Whether bold text uses the bright colors. */
  brightBold: boolean;
  /** Whether it adjusts colors that are hard to read. */
  minimumContrast: boolean;
  cursor: CursorShape;
  cursorBlink: boolean;
  /** In pixels, around the text. */
  padding: number;
  /** From 0 to 1, over the background of the app. */
  backgroundOpacity: number;
}

export interface Settings {
  language: Language;
  notifyNeedsYou: boolean;
  finishedNotices: FinishedNotices;
  /** When the usage of a plan goes over 80%. */
  notifyUsage: boolean;
  timelineRange: TimelineRange;
  /** Whether the footer shows the usage. */
  showUsage: boolean;
  /** Whether a new session gets its own copy of the project. The last choice of the user. */
  separateCopy: boolean;
  /** Whether a session gets the tools to start others. */
  orchestration: boolean;
  /** From 1 to 4. With 1, the sessions that others started start no more. */
  orchestrationLevels: number;
  appearance: Appearance;
  terminal: TerminalLook;
}

export function getSettings() {
  return invoke<Settings>("get_settings");
}

export function saveSettings(settings: Settings) {
  return invoke<void>("save_settings", { settings });
}
