import { Segmented } from "../../../components/Segmented/Segmented";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { Switch } from "../../../components/Switch/Switch";
import { useChangeSettings } from "../../../hooks/useSettings";
import { text } from "../../../i18n";
import { OrchestrationLevels } from "./OrchestrationLevels";

const LEVELS = ["1", "2", "3", "4"];

export function OrchestrationTab() {
  const { settings, change, error } = useChangeSettings();
  return (
    <SettingsPage title={text.settingsTabs.orchestration} error={error}>
      <Section title={text.splitWork} note={text.orchestrationNote}>
        <Row label={text.orchestration} hint={text.orchestrationHint}>
          <Switch
            label={text.orchestration}
            checked={settings.orchestration}
            onChange={(orchestration) => change({ orchestration })}
          />
        </Row>
        {settings.orchestration && (
          <>
            <Row label={text.orchestrationLevels} hint={text.orchestrationLevelsHint}>
              <Segmented
                label={text.orchestrationLevels}
                options={LEVELS.map((value) => ({ value, label: value }))}
                value={String(settings.orchestrationLevels)}
                onChange={(value) => change({ orchestrationLevels: Number(value) })}
              />
            </Row>
            <OrchestrationLevels levels={settings.orchestrationLevels} max={LEVELS.length} />
          </>
        )}
      </Section>
    </SettingsPage>
  );
}
