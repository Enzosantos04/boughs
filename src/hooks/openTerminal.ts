import type { QueryClient } from "@tanstack/react-query";
import type { TerminalConnection } from "../api/sessions";
import { createTerminal, registerTerminal } from "../components/Terminal/terminals";
import { sessionsKey } from "./useSessions";

/** Creates a terminal and connects it to the session that `open` returns the ID of. */
export async function openTerminal(
  queryClient: QueryClient,
  open: (connection: TerminalConnection) => Promise<string>,
) {
  const terminal = createTerminal();
  const refresh = () => queryClient.invalidateQueries({ queryKey: sessionsKey });
  try {
    const id = await open({
      size: { cols: terminal.xterm.cols, rows: terminal.xterm.rows },
      onOutput: (bytes) => terminal.xterm.write(bytes),
      onExit: () => {
        terminal.end();
        void refresh();
      },
    });
    registerTerminal(id, terminal);
    await refresh();
    return id;
  } catch (error) {
    terminal.xterm.dispose();
    throw error;
  }
}
