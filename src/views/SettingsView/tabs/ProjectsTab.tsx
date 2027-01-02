import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useEffect, useEffectEvent, useRef } from "react";
import { pickFolder } from "../../../api/dialog";
import { openProject } from "../../../api/projects";
import { Button } from "../../../components/Button/Button";
import { RemovedNotice } from "../../../components/RemovedNotice/RemovedNotice";
import { RemoveProjectDialog } from "../../../components/RemoveProjectDialog/RemoveProjectDialog";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { useProjectSelection } from "../../../context/ProjectContext";
import { folderName, isAppError } from "../../../format";
import { projectKey } from "../../../hooks/useProject";
import { projectsKey, useProjects } from "../../../hooks/useProjects";
import { useRemoveProject } from "../../../hooks/useRemoveProject";
import { useReorderProjects } from "../../../hooks/useReorderProjects";
import { useRestoreProject } from "../../../hooks/useRestoreProject";
import { useSessions } from "../../../hooks/useSessions";
import { useShortcut } from "../../../hooks/useShortcut";
import { text } from "../../../i18n";
import { ProjectsList } from "./ProjectsList";

export function ProjectsTab() {
  const { data: projects, error: projectsError } = useProjects();
  const { data: sessions, error: sessionsError } = useSessions();
  const adding = useAddProject();
  const reordering = useReorderProjects();
  const removal = useRemoveProject();
  const restoring = useRestoreProject();
  const { selectedPath, selectProject } = useProjectSelection();
  /** The removed project, if it was open behind the settings. */
  const leftRef = useRef<string | null>(null);
  useShortcut("o", addProject);

  const removing = removal.variables?.project;
  const isListed = projects?.some(({ path }) => path === removing?.path) ?? true;
  const isGone = removing !== undefined && !isListed;
  const openCount =
    isAppError(removal.error) && removal.error.kind === "ProjectInUse"
      ? (removal.error.detail as number)
      : null;
  const error =
    adding.error ??
    (openCount === null ? removal.error : null) ??
    restoring.error ??
    reordering.error ??
    projectsError ??
    sessionsError;

  function addProject() {
    if (!adding.isPending) adding.mutate();
  }

  const leaveRemoved = useEffectEvent(() => {
    if (removing && removing.path === selectedPath) {
      leftRef.current = removing.path;
      selectProject(null);
    }
    // Or the dialog would come back if the project did.
    if (openCount !== null) removal.reset();
  });
  useEffect(() => {
    if (isGone) leaveRemoved();
  }, [isGone]);

  return (
    <SettingsPage title={text.settingsTabs.projects} error={error}>
      <Section
        title={text.yourProjects}
        aside={
          <Button disabled={adding.isPending} onClick={addProject}>
            {text.openFolder}
          </Button>
        }
        note={projects?.length ? text.yourProjectsNote : null}
        isBare={!projects}
      >
        {projects?.length === 0 && <Row label={text.noProjects} />}
        {projects && projects.length > 0 && (
          <ProjectsList
            projects={projects}
            sessions={sessions}
            added={adding.data ?? null}
            onReorder={reordering.mutate}
            onRemove={(project) => {
              if (removal.isPending) return;
              leftRef.current = null;
              removal.mutate({ project, endSessions: false });
            }}
          />
        )}
      </Section>
      {removing && isListed && openCount !== null && (
        <RemoveProjectDialog project={removing} openCount={openCount} onClose={removal.reset} />
      )}
      {isGone && removal.isSuccess && (
        <RemovedNotice
          key={removing.path}
          message={text.projectRemoved(folderName(removing.path))}
          onUndo={() => {
            const { path } = removing;
            restoring.mutate(path, {
              onSuccess: () => {
                if (leftRef.current === path) selectProject(path);
              },
            });
            removal.reset();
          }}
          onExpire={removal.reset}
        />
      )}
    </SettingsPage>
  );
}

/** Unlike `useOpenProject`, leaves the screen behind the settings as it is. */
function useAddProject() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async () => {
      const folder = await pickFolder();
      return folder ? openProject(folder) : null;
    },
    onSuccess: (project) => {
      if (!project) return;
      queryClient.setQueryData(projectKey(project.path), project);
      return queryClient.invalidateQueries({ queryKey: projectsKey });
    },
  });
}
