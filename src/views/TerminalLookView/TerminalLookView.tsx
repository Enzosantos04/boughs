import { SettingsHeader } from "../../components/SettingsLayout/SettingsLayout";
import { text } from "../../i18n";

export function TerminalLookView({ onBack }: { onBack: () => void }) {
  return <SettingsHeader title={text.terminal} hint={text.escToGoBack} onBack={onBack} />;
}
