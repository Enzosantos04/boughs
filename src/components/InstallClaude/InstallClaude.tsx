import { errorMessage, isAppError } from "../../format";
import { useInstallClaude } from "../../hooks/usePrograms";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import styles from "./InstallClaude.module.css";

/** Installs or updates Claude Code, if that is what the error asks for. */
export function InstallClaude({
  error,
  className = "",
  onInstalled,
}: {
  error: unknown;
  className?: string;
  onInstalled?: () => void;
}) {
  const { install, isInstalling, error: installError } = useInstallClaude();
  const outdated = isAppError(error) && error.kind === "ClaudeOutdated";
  const missing =
    isAppError(error) && error.kind === "ExecutableNotFound" && error.detail === "claude";
  if (!outdated && !missing) return null;

  return (
    <div className={`${styles.install} ${className}`}>
      <Button disabled={isInstalling} onClick={() => install(onInstalled)}>
        {isInstalling
          ? text.installingClaude
          : outdated
            ? text.updateClaude
            : text.installClaude}
      </Button>
      {installError ? (
        <p role="alert" className={styles.error}>
          {errorMessage(installError)}
        </p>
      ) : (
        <p className={styles.hint}>
          {isInstalling ? text.installTakesTime : missing && text.installClaudeHint}
        </p>
      )}
    </div>
  );
}
