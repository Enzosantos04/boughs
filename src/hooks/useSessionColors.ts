import type { CSSProperties } from "react";
import type { Session } from "../api/sessions";
import { useTheme } from "../context/ThemeContext";
import { hasSessionColors, sessionVariables } from "../theme/themes";
import { useSettings } from "./useSettings";

/**
 * The color of the line of a session, for the `style` of what is around it.
 * `undefined` for the one of the theme. A subagent has the color of its session.
 */
export type ColorOf = (session: Session) => CSSProperties | undefined;

export function useSessionColors(): ColorOf {
  const theme = useTheme();
  const { appearance } = useSettings();
  if (!hasSessionColors(theme, appearance.lineColors)) return () => undefined;

  return ({ status, mergedAt, place }) => {
    // The ones that ended or failed look the same in every theme.
    if (status === "Stopped" || status === "Failed" || mergedAt) return undefined;
    return sessionVariables(theme, place);
  };
}
