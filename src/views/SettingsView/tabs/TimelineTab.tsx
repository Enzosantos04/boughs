import type { LineColors, LineWidth, TimelineRange } from "../../../api/settings";
import { Segmented } from "../../../components/Segmented/Segmented";
import { Row, Section, SettingsPage } from "../../../components/SettingsLayout/SettingsLayout";
import { useChangeAppearance } from "../../../hooks/useChangeAppearance";
import { useChangeSettings } from "../../../hooks/useSettings";
import { text } from "../../../i18n";
import { TimelinePreview } from "./TimelinePreview";

const RANGES: TimelineRange[] = ["twoHours", "eightHours", "oneDay"];
const LINE_COLORS: LineColors[] = ["theme", "single", "perSession"];
const LINE_WIDTHS: LineWidth[] = ["thin", "medium", "thick"];

export function TimelineTab() {
  const { settings, change, error } = useChangeSettings();
  const { appearance, changeAppearance, error: appearanceError } = useChangeAppearance();
  return (
    <SettingsPage title={text.settingsTabs.timeline} error={error ?? appearanceError}>
      <Section title={text.period}>
        <TimelinePreview />
        <Row label={text.visibleRange} hint={text.visibleRangeHint}>
          <Segmented
            label={text.visibleRange}
            options={RANGES.map((value) => ({ value, label: text.ranges[value] }))}
            value={settings.timelineRange}
            onChange={(timelineRange) => change({ timelineRange })}
          />
        </Row>
      </Section>
      <Section title={text.lines}>
        <Row label={text.lineColors}>
          <Segmented
            label={text.lineColors}
            options={LINE_COLORS.map((value) => ({ value, label: text.lineColorOptions[value] }))}
            value={appearance.lineColors}
            onChange={(lineColors) => changeAppearance({ lineColors })}
          />
        </Row>
        <Row label={text.lineWidth}>
          <Segmented
            label={text.lineWidth}
            options={LINE_WIDTHS.map((value) => ({ value, label: text.lineWidths[value] }))}
            value={appearance.lineWidth}
            onChange={(lineWidth) => changeAppearance({ lineWidth })}
          />
        </Row>
      </Section>
    </SettingsPage>
  );
}
