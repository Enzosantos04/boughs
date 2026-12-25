import { ActiveSessionProvider } from "./context/ActiveSessionContext";
import { ProjectProvider, useProjectSelection } from "./context/ProjectContext";
import { useSessions, useSessionUpdates } from "./hooks/useSessions";
import { FirstRunView } from "./views/FirstRunView/FirstRunView";
import { TimelineView } from "./views/TimelineView/TimelineView";

export function App() {
  return (
    <ProjectProvider>
      <ActiveSessionProvider>
        <CurrentView />
      </ActiveSessionProvider>
    </ProjectProvider>
  );
}

function CurrentView() {
  useSessionUpdates();
  const { selectedPath } = useProjectSelection();
  const { data: sessions, isPending } = useSessions();
  const projectPath = selectedPath ?? sessions?.[0]?.repoPath;

  if (projectPath) return <TimelineView key={projectPath} projectPath={projectPath} />;
  return isPending ? null : <FirstRunView />;
}
