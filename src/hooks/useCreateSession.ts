import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { AgentKind } from "../api/agents";
import { createSession } from "../api/sessions";
import { createTerminal, registerTerminal } from "../components/Terminal/terminals";
import { useActiveSession } from "../context/ActiveSessionContext";
import { sessionsKey } from "./useSessions";

interface NewSession {
  agent: AgentKind;
  repoPath: string;
}

export function useCreateSession() {
  const queryClient = useQueryClient();
  const { setActiveSessionId } = useActiveSession();

  return useMutation({
    mutationFn: async ({ agent, repoPath }: NewSession) => {
      const terminal = createTerminal();
      try {
        const session = await createSession({
          agent,
          repoPath,
          size: { cols: terminal.xterm.cols, rows: terminal.xterm.rows },
          onOutput: (bytes) => terminal.xterm.write(bytes),
          onExit: () => void queryClient.invalidateQueries({ queryKey: sessionsKey }),
        });
        registerTerminal(session.id, terminal);
        return session;
      } catch (error) {
        terminal.xterm.dispose();
        throw error;
      }
    },
    onSuccess: async (session) => {
      await queryClient.invalidateQueries({ queryKey: sessionsKey });
      setActiveSessionId(session.id);
    },
  });
}
