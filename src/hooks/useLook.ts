import { useLayoutEffect } from "react";
import type { Appearance } from "../api/settings";
import { applyLook } from "../theme/look";
import type { Theme } from "../theme/themes";

/** Dresses the app in the theme and in the other choices of the user. */
export function useLook(theme: Theme, appearance: Appearance) {
  useLayoutEffect(() => void applyLook(theme, appearance), [theme, appearance]);
}
