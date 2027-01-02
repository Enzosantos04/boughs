import { useQueryClient } from "@tanstack/react-query";
import type { Appearance, Settings } from "../api/settings";
import { settingsKey, useChangeSettings } from "./useSettings";

/** Like `useChangeSettings`, for what is inside `appearance`. */
export function useChangeAppearance() {
  const queryClient = useQueryClient();
  const { settings, change, error } = useChangeSettings();

  function changeAppearance(changes: Partial<Appearance>) {
    // Not the ones of this render: importing a theme takes a while, and they may be old by then.
    const current = queryClient.getQueryData<Settings>(settingsKey);
    if (current) change({ appearance: { ...current.appearance, ...changes } });
  }
  return { appearance: settings.appearance, changeAppearance, error };
}
