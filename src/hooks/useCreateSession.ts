import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { AgentKind } from "../api/agents";
import { createSession } from "../api/sessions";
import { createTerminal, registerTerminal } from "../components/Terminal/terminals";
import { sessionsKey } from "./useSessions";

interface NewSession {
  agent: AgentKind;
  prompt: string;
  repoPath: string;
}

export function useCreateSession() {
  const queryClient = useQueryClient();

  return useMutation({
    mutationFn: async (input: NewSession) => {
      const terminal = createTerminal();
      try {
        const id = await createSession({
          ...input,
          size: { cols: terminal.xterm.cols, rows: terminal.xterm.rows },
          onOutput: (bytes) => terminal.xterm.write(bytes),
          onExit: () => {
            terminal.end();
            void queryClient.invalidateQueries({ queryKey: sessionsKey });
          },
        });
        registerTerminal(id, terminal);
        return id;
      } catch (error) {
        terminal.xterm.dispose();
        throw error;
      }
    },
    onSuccess: () => queryClient.invalidateQueries({ queryKey: sessionsKey }),
  });
}
