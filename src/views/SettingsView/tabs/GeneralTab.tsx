import { useState } from "react";
import type { Language } from "../../../api/settings";
import { Logo } from "../../../components/BrandIcon/BrandIcon";
import { Button } from "../../../components/Button/Button";
import { Segmented } from "../../../components/Segmented/Segmented";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { UpdateDialog } from "../../../components/UpdateNotice/UpdateDialog";
import { useAppVersion } from "../../../hooks/usePrograms";
import { useChangeSettings } from "../../../hooks/useSettings";
import { useUpdate } from "../../../hooks/useUpdate";
import { text } from "../../../i18n";

/** Each one in its own language, for whoever does not read the current one. */
const LANGUAGES: { value: Language; label: string }[] = [
  { value: "english", label: "English" },
  { value: "portuguese", label: "Português" },
];

export function GeneralTab() {
  const { settings, change, error } = useChangeSettings();
  return (
    <SettingsPage title={text.settingsTabs.general} error={error}>
      <UpdateSection />
      <Section title={text.language}>
        <Row label={text.appLanguage} hint={text.appLanguageHint}>
          <Segmented
            label={text.appLanguage}
            options={LANGUAGES}
            value={settings.language}
            onChange={(language) => change({ language })}
          />
        </Row>
      </Section>
      <Section title={text.newSession}>
        <Row
          label={text.whereToWork}
          hint={settings.separateCopy ? text.inCopyHint : text.inFolderHint}
        >
          <Segmented
            label={text.whereToWork}
            options={[
              { value: "folder", label: text.inFolder },
              { value: "copy", label: text.inCopy },
            ]}
            value={settings.separateCopy ? "copy" : "folder"}
            onChange={(place) => change({ separateCopy: place === "copy" })}
          />
        </Row>
      </Section>
    </SettingsPage>
  );
}

function UpdateSection() {
  const { data: current } = useAppVersion();
  const available = useUpdate();
  const [isOpen, setOpen] = useState(false);
  return (
    <Section title={text.updates}>
      <Row
        icon={<Logo />}
        label={current ? text.appVersion(current) : "Boughs"}
        hint={available ? text.updateAvailable(available) : text.updatesHint}
      >
        {available && (
          <Button variant="primary" onClick={() => setOpen(true)}>
            {text.update}
          </Button>
        )}
      </Row>
      {isOpen && available && (
        <UpdateDialog version={available} onClose={() => setOpen(false)} />
      )}
    </Section>
  );
}
