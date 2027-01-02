import { Button } from "../../../components/Button/Button";
import { SettingIcon } from "../../../components/SettingIcon/SettingIcon";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { errorMessage } from "../../../format";
import { useOpenWorktreeFolder, useWorktreeFolder, useWorktrees } from "../../../hooks/useWorktrees";
import { text } from "../../../i18n";
import { WorktreesSpace } from "./WorktreesSpace";

export function WorktreesTab() {
  const { data: worktrees, error } = useWorktrees();
  return (
    <SettingsPage title={text.settingsTabs.worktrees}>
      <LocationSection />
      <Section
        title={text.diskSpace}
        note={worktrees?.length ? text.freeSpaceHint : null}
      >
        {worktrees?.length ? (
          <WorktreesSpace worktrees={worktrees} readError={error} />
        ) : error ? (
          <Row label={text.worktrees} hint={errorMessage(error)} failed />
        ) : (
          <Row label={worktrees ? text.noWorktrees : text.measuring} />
        )}
      </Section>
    </SettingsPage>
  );
}

function LocationSection() {
  const { data: folder, error: folderError } = useWorktreeFolder();
  const { mutate: openFolder, error: openError } = useOpenWorktreeFolder();
  const error = openError ?? folderError;
  return (
    <Section title={text.location}>
      <Row
        icon={<SettingIcon name="projects" />}
        label={text.folder}
        hint={error ? errorMessage(error) : (folder ?? null)}
        isPath={!error}
        failed={error !== null}
      >
        <Button onClick={() => openFolder()}>{text.open}</Button>
      </Row>
    </Section>
  );
}
