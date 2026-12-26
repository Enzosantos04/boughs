import { useSyncExternalStore } from "react";
import { useMutation, useQueryClient, useSuspenseQuery } from "@tanstack/react-query";
import { deleteTheme, importTheme, listFonts, listThemes, saveTheme } from "../api/themes";
import { currentTheme } from "../theme/themes";
import { useSettings } from "./useSettings";

export const themesKey = ["themes"] as const;

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

function subscribe(listener: () => void) {
  systemDark.addEventListener("change", listener);
  return () => systemDark.removeEventListener("change", listener);
}

export const systemIsDark = () => systemDark.matches;

/** Whether the system asks for a dark look. */
export function useSystemIsDark() {
  return useSyncExternalStore(subscribe, systemIsDark);
}

/** The ones the user made. Loaded before the first screen, so it never waits. */
export function useOwnThemes() {
  return useSuspenseQuery({ queryKey: themesKey, queryFn: listThemes }).data;
}

export function useCurrentTheme() {
  const { appearance } = useSettings();
  return currentTheme(appearance, useSystemIsDark(), useOwnThemes());
}

function useChangeThemes<Input, Output>(mutationFn: (input: Input) => Promise<Output>) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn,
    // Waits for the new list, so that who chooses the theme next finds it there.
    onSuccess: () => queryClient.invalidateQueries({ queryKey: themesKey }),
  });
}

export const useSaveTheme = () => useChangeThemes(saveTheme);
export const useDeleteTheme = () => useChangeThemes(deleteTheme);
export const useImportTheme = () => useChangeThemes(importTheme);

/** Suspends: put the picker inside a `Suspense`. */
export function useFonts() {
  return useSuspenseQuery({ queryKey: ["fonts"], queryFn: listFonts }).data;
}
