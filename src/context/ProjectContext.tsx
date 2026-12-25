import { createContext, use, useMemo, useState, type ReactNode } from "react";

interface ProjectSelection {
  /** Root of the open repository. `null` shows every project. */
  selectedPath: string | null;
  selectProject: (path: string | null) => void;
}

const ProjectContext = createContext<ProjectSelection | null>(null);

export function ProjectProvider({ children }: { children: ReactNode }) {
  const [selectedPath, selectProject] = useState<string | null>(null);
  const value = useMemo(() => ({ selectedPath, selectProject }), [selectedPath]);
  return <ProjectContext value={value}>{children}</ProjectContext>;
}

export function useProjectSelection() {
  const value = use(ProjectContext);
  if (!value) throw new Error("useProjectSelection must be used within ProjectProvider");
  return value;
}
