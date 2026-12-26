import { invoke } from "@tauri-apps/api/core";

export interface Diff {
  files: ChangedFile[];
  /** Whether the session has changes that are not in a commit yet. */
  uncommitted: boolean;
}

export interface ChangedFile {
  path: string;
  /** `null` if the file was not renamed. */
  oldPath: string | null;
  added: number;
  removed: number;
  binary: boolean;
}

/** Has no hunks if the file is binary or empty, or if only its name or mode changed. */
export interface FileDiff {
  hunks: Hunk[];
  /** Whether the end was left out for being too long. */
  truncated: boolean;
}

export interface Hunk {
  /** The function or section the lines are in. May be empty. */
  heading: string;
  lines: DiffLine[];
}

/** A line without an old number was added, and one without a new number was removed. */
export interface DiffLine {
  old: number | null;
  new: number | null;
  text: string;
}

/**
 * What the session changed since it left its base branch, committed or not.
 * Without its own copy, all that is not in a commit in the folder.
 */
export function getDiff(id: string) {
  return invoke<Diff>("get_diff", { id });
}

export function getFileDiff(id: string, { path, oldPath }: ChangedFile) {
  return invoke<FileDiff>("get_file_diff", { id, path, oldPath });
}

/** Commits what is pending, merges into the base branch and ends the session. */
export function mergeSession(id: string, message: string) {
  return invoke<void>("merge_session", { id, message });
}
