import type { CSSProperties } from "react";
import type { Session } from "../api/sessions";
import { hasSessionColors, sessionVariables } from "../theme/themes";
import { useSettings } from "./useSettings";
import { useCurrentTheme } from "./useThemes";

/** By session. It stays when the session leaves the list, and so do the ones of the others. */
const places = new Map<string, number>();
/** By project: how many sessions already have a place. */
const counts = new Map<string, number>();

/** In the order they were created. */
function placeOf({ id, repoPath }: Session) {
  let place = places.get(id);
  if (place === undefined) {
    place = counts.get(repoPath) ?? 0;
    places.set(id, place);
    counts.set(repoPath, place + 1);
  }
  return place;
}

/**
 * The color of the line of each session, for the `style` of what is around it.
 * `undefined` for the one of the theme. `sessions` has every one of the project,
 * oldest first.
 */
export function useSessionColors(sessions: Session[]) {
  const theme = useCurrentTheme();
  const { appearance } = useSettings();
  if (!hasSessionColors(theme, appearance.lineColors)) return () => undefined;

  const colors = new Map<string, CSSProperties>();
  for (const session of sessions) {
    const place = placeOf(session);
    // The ones that ended or failed look the same in every theme.
    const { status, mergedAt } = session;
    if (status === "Stopped" || status === "Failed" || mergedAt) continue;
    colors.set(session.id, sessionVariables(theme, place));
  }
  return ({ id }: Session) => colors.get(id);
}
