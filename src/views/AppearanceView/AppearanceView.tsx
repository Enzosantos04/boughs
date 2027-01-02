import { useId, type ReactNode } from "react";
import { useMutation } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import type { AppearanceMode, Density, TextSize } from "../../api/settings";
import { FontPicker } from "../../components/FontPicker/FontPicker";
import { Segmented } from "../../components/Segmented/Segmented";
import { Row, Section, SettingsPage } from "../../components/SettingsLayout/SettingsLayout";
import { Switch } from "../../components/Switch/Switch";
import { errorMessage } from "../../format";
import { useChangeAppearance } from "../../hooks/useChangeAppearance";
import { useSettings } from "../../hooks/useSettings";
import { useTheme } from "../../context/ThemeContext";
import { useImportTheme, useOwnThemes } from "../../hooks/useThemes";
import { text } from "../../i18n";
import { BUILT_IN_THEMES } from "../../theme/builtIn";
import { DEFAULT_THEMES, findTheme, isBuiltIn, type Theme } from "../../theme/themes";
import styles from "./AppearanceView.module.css";
import { ButtonColors } from "./ButtonColors";
import { ThemeCard } from "./ThemeCard";

const MODES: AppearanceMode[] = ["system", "light", "dark"];
const TEXT_SIZES: TextSize[] = ["smaller", "standard", "larger"];
const DENSITIES: Density[] = ["compact", "standard"];

export interface AppearanceViewProps {
  onCreateTheme: (base: Theme) => void;
  /** Only for the ones the user made. */
  onEditTheme: (theme: Theme) => void;
}

export function AppearanceView({ onCreateTheme, onEditTheme }: AppearanceViewProps) {
  const { appearance, changeAppearance, error } = useChangeAppearance();
  const theme = useTheme();

  const choose = ({ kind, id }: Pick<Theme, "kind" | "id">) =>
    changeAppearance(kind === "light" ? { lightTheme: id } : { darkTheme: id });

  return (
    <SettingsPage title={text.settingsTabs.appearance} error={error}>
      <Section
        title={text.theme}
        aside={
          <Segmented
            label={text.theme}
            options={MODES.map((value) => ({ value, label: text.modes[value] }))}
            value={appearance.mode}
            onChange={(mode) => changeAppearance({ mode })}
          />
        }
        isBare
      >
        <ThemeGroup kind="light" onChoose={choose} onEdit={onEditTheme}>
          <NewTheme onCreate={() => onCreateTheme(theme)} onImported={choose} />
        </ThemeGroup>
        <ThemeGroup kind="dark" onChoose={choose} onEdit={onEditTheme} />
      </Section>
      <Section title={text.interface}>
        <Row label={text.buttonColor}>
          <ButtonColors
            theme={theme}
            value={appearance.buttonColor}
            onChange={(buttonColor) => changeAppearance({ buttonColor })}
          />
        </Row>
        <Row label={text.appFont}>
          <FontPicker
            label={text.appFont}
            defaultLabel={text.systemFont}
            value={appearance.font}
            onChange={(font) => changeAppearance({ font })}
          />
        </Row>
        <Row label={text.textSize}>
          <Segmented
            label={text.textSize}
            options={TEXT_SIZES.map((value) => ({ value, label: text.textSizes[value] }))}
            value={appearance.textSize}
            onChange={(textSize) => changeAppearance({ textSize })}
          />
        </Row>
        <Row label={text.density}>
          <Segmented
            label={text.density}
            options={DENSITIES.map((value) => ({ value, label: text.densities[value] }))}
            value={appearance.density}
            onChange={(density) => changeAppearance({ density })}
          />
        </Row>
        <Row label={text.reduceMotion}>
          <Switch
            label={text.reduceMotion}
            checked={appearance.reduceMotion}
            onChange={(reduceMotion) => changeAppearance({ reduceMotion })}
          />
        </Row>
      </Section>
    </SettingsPage>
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
