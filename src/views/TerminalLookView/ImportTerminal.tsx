import { useMutation } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { importTerminalLook, type ImportedLook, type OtherTerminal } from "../../api/themes";
import { Button } from "../../components/Button/Button";
import { Row } from "../../components/SettingsLayout/SettingsLayout";
import { errorMessage } from "../../format";
import { text } from "../../i18n";
import styles from "./ImportTerminal.module.css";

const TERMINALS: { value: OtherTerminal; name: string }[] = [
  { value: "ghostty", name: "Ghostty" },
  { value: "warp", name: "Warp" },
];

/** Reads the look of another terminal, from its usual place or from a file the user chooses. */
export function ImportTerminal({ onImport }: { onImport: (look: ImportedLook) => void }) {
  const { mutate, variables, data, isPending, error } = useMutation({
    mutationFn: async ({ terminal, choose }: { terminal: OtherTerminal; choose: boolean }) => {
      const path = choose ? await open({ title: text.chooseTerminalFile }) : null;
      // The user gave up on choosing.
      if (choose && path === null) return null;
      return importTerminalLook(terminal, path);
    },
    onSuccess: (look) => look && onImport(look),
  });
  const terminal = variables?.terminal;
  const name = TERMINALS.find(({ value }) => value === terminal)?.name ?? "";

  return (
    <>
      <Row label={text.importTerminal} hint={text.importTerminalHint}>
        <div className={styles.buttons}>
          {TERMINALS.map(({ value, name }) => (
            <Button
              key={value}
              disabled={isPending}
              onClick={() => mutate({ terminal: value, choose: false })}
            >
              {name}
            </Button>
          ))}
        </div>
      </Row>
      <p role="status" className={styles.done}>
        {data && text.terminalImported(name)}
        {/* Such as with the themes that come with Warp, which nobody else can read. */}
        {data && !data.colors && ` ${text.terminalColorsNotImported}`}
      </p>
      {error && terminal && (
        <div className={styles.failed}>
          <p role="alert" className={styles.error}>
            {errorMessage(error)}
          </p>
          <Button onClick={() => mutate({ terminal, choose: true })}>
            {text.chooseTerminalFile}
          </Button>
        </div>
      )}
    </>
  );
}
