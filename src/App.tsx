import { Activity } from "react";
import { ActiveSessionProvider } from "./context/ActiveSessionContext";
import { ProjectProvider, useProjectSelection } from "./context/ProjectContext";
import { SettingsProvider, useSettingsScreen } from "./context/SettingsContext";
import { useAttachTerminals } from "./hooks/useAttachTerminals";
import { useLook } from "./hooks/useLook";
import { useProjects } from "./hooks/useProjects";
import { useSessions, useSessionUpdates } from "./hooks/useSessions";
import { useSettings } from "./hooks/useSettings";
import { useShortcut } from "./hooks/useShortcut";
import { useTerminalLook } from "./hooks/useTerminalLook";
import { FirstRunView } from "./views/FirstRunView/FirstRunView";
import { useUsageUpdates } from "./hooks/useUsage";
import { HomeView } from "./views/HomeView/HomeView";
import { SettingsView } from "./views/SettingsView/SettingsView";
import { TimelineView } from "./views/TimelineView/TimelineView";

export function App() {
  return (
    <ProjectProvider>
      <ActiveSessionProvider>
        <SettingsProvider>
          <Screens />
        </SettingsProvider>
      </ActiveSessionProvider>
    </ProjectProvider>
  );
}

function Screens() {
  useSessionUpdates();
  useAttachTerminals();
  useUsageUpdates();
  useLook();
  useTerminalLook();
  const { language } = useSettings();
  const { isOpen, openSettings, closeSettings } = useSettingsScreen();
  useShortcut(",", openSettings);

  return (
    <>
      {/* Hidden, it keeps what the user was writing. In another language, it starts over. */}
      <Activity key={language} mode={isOpen ? "hidden" : "visible"}>
        <CurrentView />
      </Activity>
      {isOpen && <SettingsView onClose={closeSettings} />}
    </>
  );
}

function CurrentView() {
  const { selectedPath } = useProjectSelection();
  const { data: projects, isPending } = useProjects();
  const { isPending: isLoadingSessions } = useSessions();

  if (selectedPath) return <TimelineView key={selectedPath} projectPath={selectedPath} />;
  // The sessions tell which project comes first.
  if (isPending || isLoadingSessions) return null;
  return projects?.length ? <HomeView projects={projects} /> : <FirstRunView />;
}
