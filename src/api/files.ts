import { invoke } from "@tauri-apps/api/core";

export type PathKind = "file" | "folder";

/** Something in the terminal that exists on the disk. */
export interface FoundPath {
  /** As it was sent. */
  candidate: string;
  /** Absolute. */
  path: string;
  kind: PathKind;
  /** Programs and scripts are only shown in their folder, never opened. */
  canOpen: boolean;
}

export interface FolderItem {
  name: string;
  /** Absolute. */
  path: string;
  kind: PathKind;
}

export type PathContent =
  | { type: "text"; text: string; /** Only the start of it, because it is long. */ truncated: boolean }
  /** Its bytes come from `readImage`. */
  | { type: "image" }
  /** Folders first, then by name. */
  | { type: "folder"; items: FolderItem[]; /** There are more. */ truncated: boolean }
  | { type: "unsupported"; reason: "binary" | "tooLarge" };

export interface OpenedPath {
  /** Absolute. */
  path: string;
  canOpen: boolean;
  /** In bytes. `null` for a folder. */
  size: number | null;
  content: PathContent;
}

/**
 * Which of the candidates exist. A relative one is looked up in the folder of the
 * session. They may be `file://` addresses. The ones that do not exist are left out.
 */
export function findPaths(id: string, candidates: string[]) {
  return invoke<FoundPath[]>("find_paths", { id, candidates });
}

export function readPath(id: string, path: string) {
  return invoke<OpenedPath>("read_path", { id, path });
}

export function readImage(id: string, path: string) {
  return invoke<ArrayBuffer>("read_image", { id, path });
}

/** Opens it in the app the system uses for it. */
export function openPath(id: string, path: string) {
  return invoke<void>("open_path", { id, path });
}

/** Shows it in Explorer, in Finder or in what the system uses for folders. */
export function revealPath(id: string, path: string) {
  return invoke<void>("reveal_path", { id, path });
}
