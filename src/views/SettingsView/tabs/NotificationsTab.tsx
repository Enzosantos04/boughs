import type { FinishedNotices } from "../../../api/settings";
import { Logo } from "../../../components/BrandIcon/BrandIcon";
import { Segmented } from "../../../components/Segmented/Segmented";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { Switch } from "../../../components/Switch/Switch";
import { useChangeSettings } from "../../../hooks/useSettings";
import { text } from "../../../i18n";
import styles from "./NotificationsTab.module.css";

const FINISHED_NOTICES: FinishedNotices[] = ["never", "allDone", "eachSubagent"];

export function NotificationsTab() {
  const { settings, change, error } = useChangeSettings();
  return (
    <SettingsPage title={text.settingsTabs.notifications} error={error}>
      <Section title={text.sessions}>
        <Example />
        <Row label={text.notifyNeedsYou} hint={text.notifyNeedsYouHint}>
          <Switch
            label={text.notifyNeedsYou}
            checked={settings.notifyNeedsYou}
            onChange={(notifyNeedsYou) => change({ notifyNeedsYou })}
          />
        </Row>
        <Row label={text.finishedNotices} hint={text.finishedNoticesHint}>
          <Segmented
            label={text.finishedNotices}
            options={FINISHED_NOTICES.map((value) => ({
              value,
              label: text.finishedNoticesOptions[value],
            }))}
            value={settings.finishedNotices}
            onChange={(finishedNotices) => change({ finishedNotices })}
          />
        </Row>
      </Section>
      <Section title={text.usage}>
        <Row label={text.notifyUsage} hint={text.notifyUsageHint}>
          <Switch
            label={text.notifyUsage}
            checked={settings.notifyUsage}
            onChange={(notifyUsage) => change({ notifyUsage })}
          />
        </Row>
      </Section>
    </SettingsPage>
  );
}

/** With the words that Rust puts in a real one. */
function Example() {
  return (
    <div className={styles.stage}>
      <div className={styles.notice} role="img" aria-label={text.notificationExample}>
        <span className={styles.icon}>
          <Logo />
        </span>
        <div className={styles.words}>
          <p className={styles.title}>{text.exampleSessions.shipping}</p>
          <p>{text.status.NeedsYou} · storefront</p>
        </div>
        <span className={styles.when}>{text.justNow}</span>
      </div>
    </div>
  );
}
