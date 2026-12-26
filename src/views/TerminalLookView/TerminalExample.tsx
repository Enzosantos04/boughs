import { FitAddon } from "@xterm/addon-fit";
import { Terminal as Xterm } from "@xterm/xterm";
import { useEffect, useRef } from "react";
import type { TerminalLook } from "../../api/settings";
import { terminalOptions, terminalVariables } from "../../components/Terminal/options";
import terminalStyles from "../../components/Terminal/Terminal.module.css";
import { text } from "../../i18n";
import type { Theme } from "../../theme/themes";
import styles from "./TerminalExample.module.css";

/** A real terminal with no process, so it looks the same as the others. */
export function TerminalExample({ look, theme }: { look: TerminalLook; theme: Theme }) {
  const ref = useRef<HTMLDivElement>(null);
  const terminal = useRef<{ xterm: Xterm; fit: FitAddon } | null>(null);

  useEffect(() => {
    const container = ref.current;
    if (!container) return;
    const xterm = new Xterm({ disableStdin: true });
    const fit = new FitAddon();
    xterm.loadAddon(fit);
    xterm.open(container);
    xterm.write(conversation());
    terminal.current = { xterm, fit };

    const observer = new ResizeObserver(() => fit.fit());
    observer.observe(container);
    return () => {
      observer.disconnect();
      xterm.dispose();
      terminal.current = null;
    };
  }, []);

  useEffect(() => {
    if (!terminal.current) return;
    const { xterm, fit } = terminal.current;
    // It never has the focus, but shows the cursor as if it had.
    xterm.options = { ...terminalOptions(look, theme), cursorInactiveStyle: look.cursor };
    fit.fit();
  }, [look, theme]);

  return (
    <div
      className={styles.example}
      role="img"
      aria-label={text.terminalExample}
      data-blink={look.cursorBlink || undefined}
      style={terminalVariables(look, theme)}
    >
      <div className={terminalStyles.frame} inert>
        <div ref={ref} className={terminalStyles.container} />
      </div>
    </div>
  );
}

const paint = (code: string) => (content: string) => `\x1b[${code}m${content}\x1b[0m`;
const bold = paint("1");
const boldGreen = paint("1;32");
const red = paint("31");
const green = paint("32");
const blue = paint("34");
const magenta = paint("35");
const gray = paint("90");
/** xterm only draws the cursor after it gets the focus or this. */
const NORMAL_SCREEN = "\x1b[?47l";

function conversation() {
  const { request, reply, changed, tests, done } = text.terminalConversation;
  const file = "src/services/checkout.ts";
  return (
    NORMAL_SCREEN +
    [
      `${gray("$")} claude`,
      "",
      `${gray(">")} ${bold(request)}`,
      "",
      `● ${reply}`,
      "",
      `${green("●")} ${bold("Update")}(${file})`,
      `  ${gray("⎿")}  ${changed}`,
      `     ${gray("42")}   ${magenta("const")} cart = ${magenta("await")} getCart(id);`,
      red("     43 - const total = cart.subtotal;"),
      green("     43 + const total = cart.subtotal + cart.shipping;"),
      "",
      `${green("●")} ${bold("Bash")}(npm test checkout)`,
      `  ${gray("⎿")}  ${boldGreen("PASS")} src/services/checkout.test.ts`,
      ...tests.map((test) => `     ${green("✓")} ${gray(test)}`),
      "",
      `● ${done} ${blue("checkout.ts:43")}.`,
      "",
      `${gray(">")} `,
    ].join("\r\n")
  );
}
