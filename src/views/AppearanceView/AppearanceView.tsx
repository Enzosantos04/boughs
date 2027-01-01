import { useId, type ReactNode } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  Appearance,
  AppearanceMode,
  Density,
  LineColors,
  LineWidth,
  Settings,
  TextSize,
} from "../../api/settings";
import { Logo } from "../../components/BrandIcon/BrandIcon";
import { Button } from "../../components/Button/Button";
import { FontPicker } from "../../components/FontPicker/FontPicker";
import { Footer } from "../../components/Footer/Footer";
import { Segmented } from "../../components/Segmented/Segmented";
import { Row, Section, SettingsHeader } from "../../components/SettingsLayout/SettingsLayout";
import { Switch } from "../../components/Switch/Switch";
import { errorMessage } from "../../format";
import { useAppVersion } from "../../hooks/usePrograms";
import { settingsKey, useSaveSettings, useSettings } from "../../hooks/useSettings";
import { useTheme } from "../../context/ThemeContext";
import { useImportTheme, useOwnThemes } from "../../hooks/useThemes";
import { text } from "../../i18n";
import { BUILT_IN_THEMES } from "../../theme/builtIn";
import { DEFAULT_THEMES, findTheme, isBuiltIn, type Theme } from "../../theme/themes";
import styles from "./AppearanceView.module.css";
import { ButtonColors } from "./ButtonColors";
import { ThemeCard } from "./ThemeCard";

const MODES: AppearanceMode[] = ["system", "light", "dark"];
const LINE_COLORS: LineColors[] = ["theme", "single", "perSession"];
const LINE_WIDTHS: LineWidth[] = ["thin", "medium", "thick"];
const TEXT_SIZES: TextSize[] = ["smaller", "standard", "larger"];
const DENSITIES: Density[] = ["compact", "standard"];
/** The first one of `--font-mono`. */
const DEFAULT_TERMINAL_FONT = "Menlo";

export interface AppearanceViewProps {
  onBack: () => void;
  onOpenTerminal: () => void;
  onCreateTheme: (base: Theme) => void;
  /** Only for the ones the user made. */
  onEditTheme: (theme: Theme) => void;
}

export function AppearanceView({
  onBack,
  onOpenTerminal,
  onCreateTheme,
  onEditTheme,
}: AppearanceViewProps) {
  const queryClient = useQueryClient();
  const { appearance, terminal } = useSettings();
  const saveSettings = useSaveSettings();
  const theme = useTheme();
  const { data: version } = useAppVersion();

  function change(changes: Partial<Appearance>) {
    // Not the ones of this render: importing a theme takes a while, and they may be old by then.
    const settings = queryClient.getQueryData<Settings>(settingsKey);
    if (!settings) return;
    saveSettings.mutate({ ...settings, appearance: { ...settings.appearance, ...changes } });
  }

  const choose = ({ kind, id }: Pick<Theme, "kind" | "id">) =>
    change(kind === "light" ? { lightTheme: id } : { darkTheme: id });
  const terminalHint = terminal.ownColors ? text.terminalOwnColors : text.terminalThemeColors;

  return (
    <div className={styles.view}>
      <SettingsHeader title={text.appearance} hint={text.escToGoBack} onBack={onBack} />
      <main className={styles.main}>
        {saveSettings.error && (
          <p role="alert" className={styles.error}>
            {errorMessage(saveSettings.error)}
          </p>
        )}
        <section className={styles.themes}>
          <div className={styles.top}>
            <h2 className={styles.heading}>{text.theme}</h2>
            <Segmented
              label={text.theme}
              options={MODES.map((value) => ({ value, label: text.modes[value] }))}
              value={appearance.mode}
              onChange={(mode) => change({ mode })}
            />
          </div>
          <ThemeGroup kind="light" onChoose={choose} onEdit={onEditTheme}>
            <NewTheme onCreate={() => onCreateTheme(theme)} onImported={choose} />
          </ThemeGroup>
          <ThemeGroup kind="dark" onChoose={choose} onEdit={onEditTheme} />
        </section>
        <div className={styles.columns}>
          <Section title={text.lines}>
            <Row label={text.lineColors}>
              <Segmented
                label={text.lineColors}
                options={LINE_COLORS.map((value) => ({
                  value,
                  label: text.lineColorOptions[value],
                }))}
                value={appearance.lineColors}
                onChange={(lineColors) => change({ lineColors })}
              />
            </Row>
            <Row label={text.lineWidth}>
              <Segmented
                label={text.lineWidth}
                options={LINE_WIDTHS.map((value) => ({ value, label: text.lineWidths[value] }))}
                value={appearance.lineWidth}
                onChange={(lineWidth) => change({ lineWidth })}
              />
            </Row>
            <Row label={text.buttonColor}>
              <ButtonColors
                theme={theme}
                value={appearance.buttonColor}
                onChange={(buttonColor) => change({ buttonColor })}
              />
            </Row>
            <Row label={text.reduceMotion}>
              <Switch
                label={text.reduceMotion}
                checked={appearance.reduceMotion}
                onChange={(reduceMotion) => change({ reduceMotion })}
              />
            </Row>
          </Section>
          <Section title={text.textAndSpace}>
            <Row label={text.appFont}>
              <FontPicker
                label={text.appFont}
                defaultLabel={text.systemFont}
                value={appearance.font}
                onChange={(font) => change({ font })}
              />
            </Row>
            <Row label={text.textSize}>
              <Segmented
                label={text.textSize}
                options={TEXT_SIZES.map((value) => ({ value, label: text.textSizes[value] }))}
                value={appearance.textSize}
                onChange={(textSize) => change({ textSize })}
              />
            </Row>
            <Row label={text.density}>
              <Segmented
                label={text.density}
                options={DENSITIES.map((value) => ({ value, label: text.densities[value] }))}
                value={appearance.density}
                onChange={(density) => change({ density })}
              />
            </Row>
            <Row
              label={text.terminal}
              hint={terminalHint(terminal.font ?? DEFAULT_TERMINAL_FONT, terminal.fontSize)}
            >
              <Button onClick={onOpenTerminal}>{text.adjust}</Button>
            </Row>
          </Section>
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

/** The themes for when the look is light, or the ones for when it is dark. */
function ThemeGroup({
  kind,
  onChoose,
  onEdit,
  children,
}: {
  kind: Theme["kind"];
  onChoose: (theme: Theme) => void;
  onEdit: (theme: Theme) => void;
  /** After the themes, in the same grid. */
  children?: ReactNode;
}) {
  const id = useId();
  const { mode, lightTheme, darkTheme } = useSettings().appearance;
  const own = useOwnThemes();
  const current = useTheme();
  const isLight = kind === "light";
  const chosen = findTheme(isLight ? lightTheme : darkTheme, kind, own);
  const followsSystem = mode === "system";
  const title = {
    light: followsSystem ? text.whenLight : text.lightThemes,
    dark: followsSystem ? text.whenDark : text.darkThemes,
  }[kind];

  function note(theme: Theme) {
    if (theme.id === current.id) return text.inUseNow;
    if (theme.id === chosen.id && followsSystem) {
      return isLight ? text.inUseByDay : text.inUseByNight;
    }
    if (!isBuiltIn(theme)) return text.yourTheme;
    return theme.id === DEFAULT_THEMES[kind] ? text.originalTheme : undefined;
  }

  return (
    <>
      <h3 id={id} className={styles.group}>
        {title}
      </h3>
      <div className={styles.grid}>
        <div role="radiogroup" className={styles.options} aria-labelledby={id}>
          {[...BUILT_IN_THEMES, ...own]
            .filter((theme) => theme.kind === kind)
            .map((theme) => (
              <ThemeCard
                key={theme.id}
                theme={theme}
                group={id}
                checked={theme.id === chosen.id}
                inUse={followsSystem || mode === kind}
                note={note(theme)}
                onChoose={() => onChoose(theme)}
                onEdit={() => onEdit(theme)}
              />
            ))}
        </div>
        {children}
      </div>
    </>
  );
}

function NewTheme({
  onCreate,
  onImported,
}: {
  onCreate: () => void;
  onImported: (theme: Theme) => void;
}) {
  const importTheme = useImportTheme();
  const importFile = useMutation({
    mutationFn: async () => {
      const path = await open({ filters: [{ name: text.themeFile, extensions: ["json"] }] });
      if (path) onImported(await importTheme.mutateAsync(path));
    },
  });
  return (
    <div className={styles.new}>
      <button type="button" className={styles.create} onClick={onCreate}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
          <path d="M8 .5v15M.5 8h15" />
        </svg>
        {text.createTheme}
      </button>
      <button
        type="button"
        className={styles.import}
        disabled={importFile.isPending}
        onClick={() => importFile.mutate()}
      >
        {text.importTheme}
      </button>
      {importFile.error && (
        <p role="alert" className={styles.importError}>
          {errorMessage(importFile.error)}
        </p>
      )}
    </div>
  );
}
