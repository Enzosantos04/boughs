import { invoke } from "@tauri-apps/api/core";
import type { Theme } from "../theme/themes";
import type { CursorShape, TerminalColors } from "./settings";

/** The ones the user made, by name. */
export function listThemes() {
  return invoke<Theme[]>("list_themes");
}

/** Creates it, or replaces the one with the same ID. */
export function saveTheme(theme: Theme) {
  return invoke<void>("save_theme", { theme });
}

export function deleteTheme(id: string) {
  return invoke<void>("delete_theme", { id });
}

export function exportTheme(theme: Theme, path: string) {
  return invoke<void>("export_theme", { theme, path });
}

/** Saves the theme of the file with a new ID and returns it. */
export function importTheme(path: string) {
  return invoke<Theme>("import_theme", { path });
}

export interface Font {
  name: string;
  monospaced: boolean;
}

/** The families installed in the system, by name. */
export function listFonts() {
  return invoke<Font[]>("list_fonts");
}

export type OtherTerminal = "ghostty" | "warp";

/** `null` in what the other terminal does not say. */
export interface ImportedLook {
  colors: TerminalColors | null;
  font: string | null;
  fontSize: number | null;
  cursor: CursorShape | null;
  cursorBlink: boolean | null;
  padding: number | null;
  backgroundOpacity: number | null;
}

/** Only reads. `path` is for a file the user chose, instead of the usual place. */
export function importTerminalLook(terminal: OtherTerminal, path: string | null) {
  return invoke<ImportedLook>("import_terminal_look", { terminal, path });
}
