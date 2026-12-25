import { createContext, use, useMemo, useState, type ReactNode } from "react";

interface ProjectSelection {
  /** Root of the repository the user picked last, if any. */
  selectedPath: string | null;
  selectProject: (path: string) => void;
}

const STORAGE_KEY = "boughs.project";
const ProjectContext = createContext<ProjectSelection | null>(null);

export function ProjectProvider({ children }: { children: ReactNode }) {
  const [selectedPath, setSelectedPath] = useState(() => localStorage.getItem(STORAGE_KEY));
  const value = useMemo(
    () => ({
      selectedPath,
      selectProject: (path: string) => {
        localStorage.setItem(STORAGE_KEY, path);
        setSelectedPath(path);
      },
    }),
    [selectedPath],
  );
  return <ProjectContext value={value}>{children}</ProjectContext>;
}

export function useProjectSelection() {
  const value = use(ProjectContext);
  if (!value) throw new Error("useProjectSelection must be used within ProjectProvider");
  return value;
}
