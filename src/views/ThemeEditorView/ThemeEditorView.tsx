import { useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { exportTheme } from "../../api/themes";
import { Logo } from "../../components/BrandIcon/BrandIcon";
import { Button } from "../../components/Button/Button";
import { Footer } from "../../components/Footer/Footer";
import { SettingsHeader } from "../../components/SettingsLayout/SettingsLayout";
import { errorMessage } from "../../format";
import { useAppVersion } from "../../hooks/usePrograms";
import { useSaveSettings, useSettings } from "../../hooks/useSettings";
import { useDeleteTheme, useImportTheme, useOwnThemes, useSaveTheme } from "../../hooks/useThemes";
import { text } from "../../i18n";
import { themeName, type Theme } from "../../theme/themes";
import { ColorList } from "./ColorList";
import { ConfirmDialog } from "./ConfirmDialog";
import { ContrastChecks } from "./ContrastChecks";
import { findBase, isSameTheme, withoutTheme, withTheme } from "./draft";
import { pickExportPath, pickThemeFile } from "./themeFile";
import { ThemePreview } from "./ThemePreview";
import styles from "./ThemeEditorView.module.css";

export interface ThemeEditorViewProps {
  /** As it was when the editor opened. */
  theme: Theme;
  /** Whether it was never saved. */
  isNew: boolean;
  onClose: () => void;
}

/** Changes a copy of the theme. Nothing outside the preview changes until it is saved. */
export function ThemeEditorView({ theme, isNew, onClose }: ThemeEditorViewProps) {
  const settings = useSettings();
  const ownThemes = useOwnThemes();
  const saveSettings = useSaveSettings();
  const saveTheme = useSaveTheme();
  const deleteTheme = useDeleteTheme();
  const importTheme = useImportTheme();
  const { data: version } = useAppVersion();
  /** One at a time, with a single place for the errors. */
  const { mutate: run, isPending, error, reset } = useMutation({
    mutationFn: (action: () => Promise<void>) => action(),
  });

  const [original, setOriginal] = useState(theme);
  const [isStored, setStored] = useState(!isNew);
  const [draft, setDraft] = useState(theme);
  const [wasExported, setExported] = useState(false);
  /** What waits for the user to confirm. */
  const [asking, setAsking] = useState<"close" | "import" | "delete" | null>(null);

  const typedName = themeName(draft);
  const name = typedName.trim();
  const base = findBase(draft, ownThemes);
  const hasChanges = !isSameTheme(draft, original);
  const isSaving = saveTheme.isPending || saveSettings.isPending;

  function edit(next: Theme) {
    setDraft(next);
    setExported(false);
  }

  function ask(question: typeof asking) {
    reset();
    setExported(false);
    setAsking(question);
  }

  function leave() {
    if (isPending) return;
    if (hasChanges) ask("close");
    else onClose();
  }

  const save = () =>
    run(async () => {
      const saved = { ...draft, name };
      await saveTheme.mutateAsync(saved);
      // If the settings fail, the theme is there anyway.
      setOriginal(saved);
      setDraft(saved);
      setStored(true);
      const appearance = withTheme(settings.appearance, saved);
      await saveSettings.mutateAsync({ ...settings, appearance });
      onClose();
    });

  const remove = () =>
    run(async () => {
      const { lightTheme, darkTheme } = settings.appearance;
      if ([lightTheme, darkTheme].includes(original.id)) {
        const appearance = withoutTheme(settings.appearance, original.id);
        await saveSettings.mutateAsync({ ...settings, appearance });
      }
      await deleteTheme.mutateAsync(original.id);
      onClose();
    });

  const exportFile = () => {
    setExported(false);
    run(async () => {
      const path = await pickExportPath(name);
      if (path === null) return;
      await exportTheme({ ...draft, name }, path);
      setExported(true);
    });
  };

  const importFile = () => {
    setAsking(null);
    setExported(false);
    run(async () => {
      const path = await pickThemeFile();
      if (path === null) return;
      const imported = await importTheme.mutateAsync(path);
      setOriginal(imported);
      setDraft(imported);
      setStored(true);
    });
  };

  return (
    <div className={styles.view}>
      <SettingsHeader
        title={
          <div className={styles.title}>
            <h1 className={styles.name} data-name={typedName || text.themeName}>
              <input
                value={typedName}
                placeholder={text.themeName}
                aria-label={text.themeName}
                aria-invalid={!name}
                // Or it would not get as narrow as a short name.
                size={1}
                maxLength={60}
                spellCheck={false}
                onChange={(event) => edit({ ...draft, name: event.target.value })}
              />
            </h1>
            {base && <span className={styles.base}>{text.basedOnTheme(themeName(base))}</span>}
          </div>
        }
        onBack={leave}
      >
        <div className={styles.actions}>
          <Button variant="quiet" disabled={isPending} onClick={onClose}>
            {text.discard}
          </Button>
          <Button variant="primary" disabled={!name || isPending} onClick={save}>
            {isSaving ? text.savingTheme : text.saveTheme}
          </Button>
        </div>
      </SettingsHeader>

      {error && !asking && (
        <p role="alert" className={styles.error}>
          {errorMessage(error)}
        </p>
      )}
      <main className={styles.main}>
        <div className={styles.colors}>
          <ColorList draft={draft} original={original} onChange={edit} />
          <div className={styles.file}>
            {base && <p className={styles.hint}>{text.unchangedColors(themeName(base))}</p>}
            <div className={styles.fileActions}>
              <Button disabled={!name || isPending} onClick={exportFile}>
                {text.exportFile}
              </Button>
              <Button
                variant="quiet"
                disabled={isPending}
                onClick={() => (hasChanges ? ask("import") : importFile())}
              >
                {text.importFile}
              </Button>
              {isStored && (
                <Button
                  variant="quiet"
                  className={styles.delete}
                  disabled={isPending}
                  onClick={() => ask("delete")}
                >
                  {text.deleteTheme}
                </Button>
              )}
            </div>
            <p role="status" className={styles.hint}>
              {wasExported && text.themeExported}
            </p>
          </div>
        </div>
        <div className={styles.result}>
          <ThemePreview theme={draft} />
          <ContrastChecks theme={draft} />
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

      {asking && (
        <ConfirmDialog
          title={
            asking === "delete" ? text.deleteThemeQuestion(themeName(original)) : text.discardChanges
          }
          hint={asking === "delete" ? text.deleteThemeHint : text.discardChangesHint}
          action={asking === "delete" ? text.deleteTheme : text.discard}
          isPending={isPending}
          error={error}
          onConfirm={{ close: onClose, import: importFile, delete: remove }[asking]}
          onClose={() => {
            reset();
            setAsking(null);
          }}
        />
      )}
    </div>
  );
}
