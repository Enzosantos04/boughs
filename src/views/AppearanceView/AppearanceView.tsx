import { SettingsHeader } from "../../components/SettingsLayout/SettingsLayout";
import { text } from "../../i18n";
import type { Theme } from "../../theme/themes";

export interface AppearanceViewProps {
  onBack: () => void;
  onOpenTerminal: () => void;
  onCreateTheme: (base: Theme) => void;
  /** Only for the ones the user made. */
  onEditTheme: (theme: Theme) => void;
}

export function AppearanceView({ onBack }: AppearanceViewProps) {
  return <SettingsHeader title={text.appearance} hint={text.escToGoBack} onBack={onBack} />;
}
