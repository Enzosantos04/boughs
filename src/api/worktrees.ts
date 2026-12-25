import { invoke } from "@tauri-apps/api/core";

/** Why deleting a worktree would lose something. */
export type KeepReason = "sessionOpen" | "uncommitted" | "otherBranch" | "unknown";

/** A worktree that takes space on the disk. */
export interface StoredWorktree {
  sessionId: string;
  prompt: string | null;
  repoPath: string;
  branch: string;
  /** Last thing that happened in the session. ISO 8601, in UTC. */
  updatedAt: string;
  merged: boolean;
  /** In bytes. */
  size: number;
  /** `null` if it can be deleted. */
  kept: KeepReason | null;
}

/** Where the worktrees are, with `~` for the user's folder. */
export async function getWorktreeFolder() {
  const { shortPath } = await invoke<{ shortPath: string }>("get_worktree_folder");
  return shortPath;
}

export function openWorktreeFolder() {
  return invoke<void>("open_worktree_folder");
}

/** The largest first. May take a few seconds. */
export function listWorktrees() {
  return invoke<StoredWorktree[]>("list_worktrees");
}

/** Keeps the branch. Resuming the session brings the folder back. */
export function deleteWorktree(sessionId: string) {
  return invoke<void>("delete_worktree", { id: sessionId });
}
