import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect } from "react";

/** Calls `onDrop` with the first item dropped on the window. */
export function useFolderDrop(onDrop: (path: string) => void) {
  useEffect(() => {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "drop" && payload.paths[0]) onDrop(payload.paths[0]);
    });
    return () => void listening.then((stop) => stop());
  }, [onDrop]);
}
