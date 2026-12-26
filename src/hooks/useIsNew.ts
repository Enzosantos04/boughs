import { useState } from "react";

/** Counts the time to open the screen that shows it. */
const NEW_MS = 4_000;

/** Whether something had just happened when it was first shown, to animate its arrival. */
export function useIsNew(at: string | null) {
  const [isNew] = useState(() => at !== null && Date.now() - Date.parse(at) < NEW_MS);
  return isNew;
}
