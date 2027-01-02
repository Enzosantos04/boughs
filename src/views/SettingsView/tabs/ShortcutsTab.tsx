import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { text } from "../../../i18n";
import { openClickLabels, shortcutLabels } from "../../../platform";
import styles from "./ShortcutsTab.module.css";

export function ShortcutsTab() {
  const click = text.click.toLowerCase();
  return (
    <SettingsPage title={text.settingsTabs.shortcuts}>
      <Section title={text.settingsTabs.general}>
        <ShortcutRow label={text.newSession} keys={keysOf(shortcutLabels.newSession)} />
        <ShortcutRow
          label={text.startDescribedSession}
          keys={keysOf(shortcutLabels.startSession)}
        />
        <ShortcutRow label={text.settings} keys={keysOf(shortcutLabels.settings)} />
      </Section>
      <Section title={text.homeScreen}>
        <ShortcutRow label={text.openFolder} keys={keysOf(shortcutLabels.openFolder)} />
        <ShortcutRow
          label={text.moveSelectedProject}
          keys={keysOf(shortcutLabels.moveProject)}
        />
        <ShortcutRow label={text.removeProject} keys={keysOf(shortcutLabels.removeProject)} />
      </Section>
      <Section title={text.openSession}>
        <ShortcutRow label={text.collapseSession} keys={keysOf(shortcutLabels.up)} />
      </Section>
      <Section title={text.terminalPaths}>
        <ShortcutRow label={text.openInBoughs} keys={[...keysOf(openClickLabels.here), click]} />
        <ShortcutRow label={text.openInOtherApp} keys={[...keysOf(openClickLabels.app), click]} />
      </Section>
    </SettingsPage>
  );
}

function ShortcutRow({ label, keys }: { label: string; keys: string[] }) {
  return (
    <Row label={label}>
      <kbd className={styles.shortcut}>
        {keys.map((key) => (
          <kbd key={key} className={styles.key}>
            {key}
          </kbd>
        ))}
      </kbd>
    </Row>
  );
}

/** macOS writes one symbol for each key, mostly with nothing between them. */
function keysOf(label: string) {
  if (label.includes("+")) return label.split("+").filter(Boolean);
  return /^\w+$/.test(label) ? [label] : [...label];
}
