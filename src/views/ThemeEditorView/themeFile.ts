import { open, save } from "@tauri-apps/plugin-dialog";
import { text } from "../../i18n";

const filters = () => [{ name: text.themeFile, extensions: ["json"] }];

/** Returns `null` if the user cancels. */
export function pickThemeFile() {
  return open({ title: text.importTheme, filters: filters() });
}

/** Returns `null` if the user cancels. */
export function pickExportPath(name: string) {
  // What the systems do not accept in the name of a file.
  const file = name.replace(/[\\/:*?"<>|]/g, "-");
  return save({ title: text.exportFile, defaultPath: `${file}.json`, filters: filters() });
}
