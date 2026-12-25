import { invoke } from "@tauri-apps/api/core";

export interface Project {
  /** Root of the repository. */
  path: string;
  branch: string;
}

export function getProject(folder: string) {
  return invoke<Project>("get_project", { folder });
}
