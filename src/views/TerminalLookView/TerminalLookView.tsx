import type { CursorShape, TerminalLook } from "../../api/settings";
import type { ImportedLook } from "../../api/themes";
import { Logo } from "../../components/BrandIcon/BrandIcon";
import { FontPicker } from "../../components/FontPicker/FontPicker";
import { Footer } from "../../components/Footer/Footer";
import { Segmented } from "../../components/Segmented/Segmented";
import { Row, Section, SettingsHeader } from "../../components/SettingsLayout/SettingsLayout";
import { Slider } from "../../components/Slider/Slider";
import { Stepper } from "../../components/Stepper/Stepper";
import { Switch } from "../../components/Switch/Switch";
import { lookColors } from "../../components/Terminal/options";
import { errorMessage } from "../../format";
import { useAppVersion } from "../../hooks/usePrograms";
import { useCurrentTheme } from "../../hooks/useThemes";
import { locale, text } from "../../i18n";
import { terminalColors } from "../../theme/themes";
import { AnsiColors } from "./AnsiColors";
import { ImportTerminal } from "./ImportTerminal";
import { TerminalExample } from "./TerminalExample";
import styles from "./TerminalLookView.module.css";
import { useLookDraft } from "./useLookDraft";

const CURSORS: CursorShape[] = ["block", "bar", "underline"];
const FONT_SIZE = { min: 6, max: 32 };
const PADDING = { min: 0, max: 64 };

export function TerminalLookView({ onBack }: { onBack: () => void }) {
  const theme = useCurrentTheme();
  const { look, change, error } = useLookDraft();
  const { data: version } = useAppVersion();
  const colors = lookColors(look, theme);

  return (
    <div className={styles.view}>
      <SettingsHeader title={text.terminal} hint={text.escToGoBack} onBack={onBack} />
      <main className={styles.main}>
        {error && (
          <p role="alert" className={styles.error}>
            {errorMessage(error)}
          </p>
        )}
        <div className={styles.columns}>
          <div className={styles.options}>
            <Section title={text.terminalColors}>
              <Row label={text.terminalColorSource}>
                <Segmented
                  label={text.terminalColorSource}
                  options={[
                    { value: "theme", label: text.terminalColorSources.theme },
                    { value: "own", label: text.terminalColorSources.own },
                  ]}
                  value={look.ownColors ? "own" : "theme"}
                  onChange={(source) =>
                    change(
                      source === "own"
                        ? { ownColors: true, colors: look.colors ?? terminalColors(theme) }
                        : { ownColors: false },
                    )
                  }
                />
              </Row>
              <ImportTerminal onImport={(imported) => change(changesFrom(imported))} />
            </Section>
            <Section title={text.terminalText}>
              <Row label={text.terminalFont}>
                <FontPicker
                  label={text.terminalFont}
                  defaultLabel={text.defaultFont}
                  monospacedOnly
                  value={look.font}
                  onChange={(font) => change({ font })}
                />
              </Row>
              <Row label={text.terminalFontSize}>
                <Stepper
                  label={text.terminalFontSize}
                  {...FONT_SIZE}
                  value={look.fontSize}
                  format={(size) => size.toLocaleString(locale)}
                  onChange={(fontSize) => change({ fontSize })}
                />
              </Row>
              <Row label={text.terminalLineHeight}>
                <Stepper
                  label={text.terminalLineHeight}
                  min={1}
                  max={2}
                  step={0.1}
                  value={look.lineHeight}
                  format={(height) => height.toLocaleString(locale, { minimumFractionDigits: 1 })}
                  onChange={(lineHeight) => change({ lineHeight })}
                />
              </Row>
              <Row label={text.brightBold}>
                <Switch
                  label={text.brightBold}
                  checked={look.brightBold}
                  onChange={(brightBold) => change({ brightBold })}
                />
              </Row>
              <Row label={text.minimumContrast}>
                <Segmented
                  label={text.minimumContrast}
                  options={[
                    { value: "automatic", label: text.minimumContrastOptions.automatic },
                    { value: "off", label: text.minimumContrastOptions.off },
                  ]}
                  value={look.minimumContrast ? "automatic" : "off"}
                  onChange={(value) => change({ minimumContrast: value === "automatic" })}
                />
              </Row>
            </Section>
            <Section title={text.cursorAndSpace}>
              <Row label={text.cursor}>
                <Segmented
                  label={text.cursor}
                  options={CURSORS.map((value) => ({ value, label: text.cursors[value] }))}
                  value={look.cursor}
                  onChange={(cursor) => change({ cursor })}
                />
              </Row>
              <Row label={text.cursorBlink}>
                <Switch
                  label={text.cursorBlink}
                  checked={look.cursorBlink}
                  onChange={(cursorBlink) => change({ cursorBlink })}
                />
              </Row>
              <Row label={text.terminalPadding}>
                <Stepper
                  label={text.terminalPadding}
                  {...PADDING}
                  value={look.padding}
                  onChange={(padding) => change({ padding })}
                />
              </Row>
              <Row label={text.backgroundOpacity}>
                <Slider
                  label={text.backgroundOpacity}
                  min={0}
                  max={1}
                  step={0.01}
                  value={look.backgroundOpacity}
                  format={(opacity) => opacity.toLocaleString(locale, { style: "percent" })}
                  onChange={(backgroundOpacity) => change({ backgroundOpacity })}
                />
              </Row>
            </Section>
          </div>
          <div className={styles.result}>
            <TerminalExample look={look} theme={theme} />
            <AnsiColors
              colors={colors.ansi}
              theme={theme}
              // The others stay as they are on screen, even if they came from the theme.
              onChange={(ansi) => change({ ownColors: true, colors: { ...colors, ansi } })}
            />
          </div>
        </div>
      </main>
      <Footer>
        {version && (
          <span className={styles.version}>
            <Logo className={styles.logo} />
            {text.appVersion(version)}
          </span>
        )}
      </Footer>
    </div>
  );
}

/** Only what the other terminal says, within the limits of this screen. */
function changesFrom({ colors, fontSize, padding, ...others }: ImportedLook) {
  const changes: Partial<TerminalLook> = Object.fromEntries(
    Object.entries(others).filter(([, value]) => value !== null),
  );
  if (colors) Object.assign(changes, { colors, ownColors: true });
  if (fontSize !== null) changes.fontSize = clamp(fontSize, FONT_SIZE);
  if (padding !== null) changes.padding = clamp(padding, PADDING);
  return changes;
}

function clamp(value: number, { min, max }: { min: number; max: number }) {
  return Math.min(max, Math.max(min, value));
}
