import { useEffect } from "react";
import { setSessionOnScreen } from "../api/notifications";

/** Tells Rust which session the user sees, so that it sends no notification about it. */
export function useSessionOnScreen(id: string | null) {
  useEffect(() => {
    if (id === null) return;
    void setSessionOnScreen(id);
    // Also runs when the settings cover the session.
    return () => void setSessionOnScreen(null);
  }, [id]);
}
