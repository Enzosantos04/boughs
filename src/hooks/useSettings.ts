import { useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { getSettings, saveSettings, type Settings } from "../api/settings";
import { setLanguage } from "../i18n";

export const settingsKey = ["settings"] as const;

/** Loaded before the first screen, so it never waits. */
export function useSettings() {
  return useSuspenseQuery({ queryKey: settingsKey, queryFn: getSettings }).data;
}

/** Applies the change right away and undoes it if it cannot be saved. */
export function useSaveSettings() {
  const queryClient = useQueryClient();
  const apply = (settings: Settings) => {
    setLanguage(settings.language);
    queryClient.setQueryData(settingsKey, settings);
  };

  return useMutation({
    mutationFn: saveSettings,
    // One at a time, in the order the user made them.
    scope: { id: "settings" },
    onMutate: (settings) => {
      const previous = queryClient.getQueryData<Settings>(settingsKey);
      apply(settings);
      return previous;
    },
    onError: (_error, _settings, previous) => {
      if (previous) apply(previous);
    },
  });
}

/** For the screens that change them one by one. */
export function useChangeSettings() {
  const queryClient = useQueryClient();
  const settings = useSettings();
  const { mutate, error } = useSaveSettings();

  function change(changes: Partial<Settings>) {
    // Not the ones of this render: what was chosen in a dialog may come much later.
    const current = queryClient.getQueryData<Settings>(settingsKey);
    if (current) mutate({ ...current, ...changes });
  }
  return { settings, change, error };
}
