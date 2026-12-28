import { invoke } from "@tauri-apps/api/core";

export interface Project {
  /** Root of the repository, or the folder itself if it is outside git. */
  path: string;
  /** `null` in a folder without git. */
  branch: string | null;
  /** It has no git, and Boughs starts it with the next session. */
  canStartGit: boolean;
}

/** A project the user has opened before. */
export interface RecentProject {
  path: string;
  /** With `~` for the user's folder. */
  shortPath: string;
  /** `null` if the folder is gone or is not on a branch. */
  branch: string | null;
  /** A folder without git, which has no branch. */
  isPlain: boolean;
  /** ISO 8601, in UTC. */
  openedAt: string;
}

/** A repository where the user has run Claude Code. */
export interface SuggestedProject {
  path: string;
  /** With `~` for the user's folder. */
  shortPath: string;
  /** ISO 8601, in UTC. */
  usedAt: string;
}

export function getProject(folder: string) {
  return invoke<Project>("get_project", { folder });
}

/** Like `getProject`, and remembers that the user opened it. */
export function openProject(folder: string) {
  return invoke<Project>("open_project", { folder });
}

/** In the order of the user. */
export function listProjects() {
  return invoke<RecentProject[]>("list_projects");
}

/** Nothing is deleted from the disk. Fails if there are open sessions, unless it can end them. */
export function removeProject(path: string, endSessions: boolean) {
  return invoke<void>("remove_project", { path, endSessions });
}

/** Undoes `removeProject`: it goes back to where it was. */
export function restoreProject(path: string) {
  return invoke<void>("restore_project", { path });
}

/** Saves the order of the list. */
export function reorderProjects(paths: string[]) {
  return invoke<void>("reorder_projects", { paths });
}

/** For the first run. The last used first. */
export function listSuggestedProjects() {
  return invoke<SuggestedProject[]>("list_suggested_projects");
}
