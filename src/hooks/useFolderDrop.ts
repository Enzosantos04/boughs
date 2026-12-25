import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useState } from "react";

/**
 * Calls `onDrop` with the first item dropped on the window. Returns whether
 * something is being dragged over it.
 */
export function useFolderDrop(onDrop: (path: string) => void) {
  const [isOver, setIsOver] = useState(false);

  useEffect(() => {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setIsOver(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop" && payload.paths[0]) onDrop(payload.paths[0]);
    });
    return () => void listening.then((stop) => stop());
  }, [onDrop]);

  return isOver;
}
