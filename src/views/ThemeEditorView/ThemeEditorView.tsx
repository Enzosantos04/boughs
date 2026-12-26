import { SettingsHeader } from "../../components/SettingsLayout/SettingsLayout";
import { themeName, type Theme } from "../../theme/themes";

export interface ThemeEditorViewProps {
  /** As it was when the editor opened. */
  theme: Theme;
  /** Whether it was never saved. */
  isNew: boolean;
  onClose: () => void;
}

export function ThemeEditorView({ theme, onClose }: ThemeEditorViewProps) {
  return <SettingsHeader title={themeName(theme)} onBack={onClose} />;
}
