import { Activity } from "react";
import { ActiveSessionProvider } from "./context/ActiveSessionContext";
import { ProjectProvider, useProjectSelection } from "./context/ProjectContext";
import { SettingsProvider, useSettingsScreen } from "./context/SettingsContext";
import { ThemeProvider } from "./context/ThemeContext";
import { useAttachTerminals } from "./hooks/useAttachTerminals";
import { useOpenFromNotification } from "./hooks/useOpenFromNotification";
import { useProjects } from "./hooks/useProjects";
import { useSessions, useSessionUpdates } from "./hooks/useSessions";
import { useSettings } from "./hooks/useSettings";
import { useShortcut } from "./hooks/useShortcut";
import { useShowWindow } from "./hooks/useShowWindow";
import { useUsageUpdates } from "./hooks/useUsage";
import { SettingsView } from "./views/SettingsView/SettingsView";
import { StartView } from "./views/StartView/StartView";
import { TimelineView } from "./views/TimelineView/TimelineView";

export function App() {
  return (
    <ThemeProvider>
      <ProjectProvider>
        <ActiveSessionProvider>
          <SettingsProvider>
            <Screens />
          </SettingsProvider>
        </ActiveSessionProvider>
      </ProjectProvider>
    </ThemeProvider>
  );
}

function Screens() {
  useSessionUpdates();
  useAttachTerminals();
  useUsageUpdates();
  useShowWindow();
  useOpenFromNotification();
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
  // Without the sessions, every project would look idle for a moment.
  if (isPending || isLoadingSessions) return null;
  return <StartView projects={projects ?? []} />;
}
