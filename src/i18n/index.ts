import type { Language } from "../api/settings";
import { en, type Text } from "./en";
import { pt } from "./pt";

/** The texts in the chosen language. Read them while rendering: they change with it. */
export let text: Text = en;
/** For dates and numbers. */
export let locale = "en";

export function setLanguage(language: Language) {
  [text, locale] = language === "portuguese" ? [pt, "pt-BR"] : [en, "en"];
  document.documentElement.lang = locale;
}
