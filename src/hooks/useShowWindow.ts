import { useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

/**
 * The window starts hidden, and shows with the first screen already in the theme.
 * If this never runs, Rust shows it after a while.
 */
export function useShowWindow() {
  useEffect(() => {
    getCurrentWindow()
      .show()
      .catch((error: unknown) => console.error("show window:", error));
  }, []);
}
