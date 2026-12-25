import { ActiveSessionProvider } from "./context/ActiveSessionContext";
import { ProjectProvider, useProjectSelection } from "./context/ProjectContext";
import { useProjects } from "./hooks/useProjects";
import { useSessions, useSessionUpdates } from "./hooks/useSessions";
import { FirstRunView } from "./views/FirstRunView/FirstRunView";
import { useUsageUpdates } from "./hooks/useUsage";
import { HomeView } from "./views/HomeView/HomeView";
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
  useUsageUpdates();
  const { selectedPath } = useProjectSelection();
  const { data: projects, isPending } = useProjects();
  const { isPending: isLoadingSessions } = useSessions();

  if (selectedPath) return <TimelineView key={selectedPath} projectPath={selectedPath} />;
  // The sessions tell which project comes first.
  if (isPending || isLoadingSessions) return null;
  return projects?.length ? <HomeView projects={projects} /> : <FirstRunView />;
}
