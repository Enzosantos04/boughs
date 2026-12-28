import type { RecentProject } from "../../api/projects";
import { RemovedNotice } from "../../components/RemovedNotice/RemovedNotice";
import { RemoveProjectDialog } from "../../components/RemoveProjectDialog/RemoveProjectDialog";
import { folderName, isAppError } from "../../format";
import { useRemoveProject } from "../../hooks/useRemoveProject";
import { useRestoreProject } from "../../hooks/useRestoreProject";
import { text } from "../../i18n";
import { FirstRunView } from "../FirstRunView/FirstRunView";
import { HomeView } from "../HomeView/HomeView";

/** The screen without an open project. The undo stays when the last project is removed. */
export function StartView({ projects }: { projects: RecentProject[] }) {
  const removal = useRemoveProject();
  const restoring = useRestoreProject();
  const removing = removal.variables?.project;
  const openCount =
    isAppError(removal.error) && removal.error.kind === "ProjectInUse"
      ? (removal.error.detail as number)
      : null;
  const error = (openCount === null ? removal.error : null) ?? restoring.error;

  return (
    <>
      {projects.length > 0 ? (
        <HomeView
          projects={projects}
          error={error}
          onRemove={(project) => {
            if (!removal.isPending) removal.mutate({ project, endSessions: false });
          }}
        />
      ) : (
        <FirstRunView error={error} />
      )}
      {removing && openCount !== null && projects.some(({ path }) => path === removing.path) && (
        <RemoveProjectDialog project={removing} openCount={openCount} onClose={removal.reset} />
      )}
      {removing && removal.isSuccess && (
        <RemovedNotice
          key={removing.path}
          message={text.projectRemoved(folderName(removing.path))}
          onUndo={() => {
            restoring.mutate(removing.path);
            removal.reset();
          }}
          onExpire={removal.reset}
        />
      )}
    </>
  );
}
