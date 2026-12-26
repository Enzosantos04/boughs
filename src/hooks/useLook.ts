import { useLayoutEffect } from "react";
import { applyLook } from "../theme/look";
import { useSettings } from "./useSettings";
import { useCurrentTheme } from "./useThemes";

/** Dresses the app in the theme and in the other choices of the user. */
export function useLook() {
  const { appearance } = useSettings();
  const theme = useCurrentTheme();
  useLayoutEffect(() => applyLook(theme, appearance), [theme, appearance]);
}
