import { useState, type FormEvent } from "react";
import type { AgentKind } from "../../api/agents";
import { pickFolder } from "../../api/dialog";
import { AgentPicker } from "../../components/AgentPicker/AgentPicker";
import { Button } from "../../components/Button/Button";
import { useAgents } from "../../hooks/useAgents";
import { useCreateSession } from "../../hooks/useCreateSession";
import styles from "./NewSessionView.module.css";

export function NewSessionView() {
  const { data: agents = [], error: agentsError } = useAgents();
  const createSession = useCreateSession();
  const [chosenAgent, setChosenAgent] = useState<AgentKind | null>(null);
  const [cwd, setCwd] = useState<string | null>(null);

  const agent = chosenAgent ?? agents.find(({ supported }) => supported)?.kind ?? null;
  const error = createSession.error ?? agentsError;

  async function chooseFolder() {
    const folder = await pickFolder();
    if (folder) setCwd(folder);
  }

  function start(event: FormEvent) {
    event.preventDefault();
    if (agent && cwd) createSession.mutate({ agent, cwd });
  }

  return (
    <main className={styles.view}>
      <form className={styles.form} onSubmit={start}>
        <h1 className={styles.title}>Nova sessão</h1>
        <AgentPicker agents={agents} value={agent} onChange={setChosenAgent} />
        <div>
          <p className={styles.label}>Pasta</p>
          <div className={styles.folder}>
            <span className={styles.path} title={cwd ?? undefined}>
              {cwd ?? "Nenhuma pasta escolhida"}
            </span>
            <Button onClick={chooseFolder}>{cwd ? "Trocar" : "Escolher"}</Button>
          </div>
        </div>
        <Button
          type="submit"
          variant="primary"
          disabled={!agent || !cwd || createSession.isPending}
        >
          {createSession.isPending ? "Iniciando…" : "Iniciar sessão"}
        </Button>
        {error && (
          <p role="alert" className={styles.error}>
            {String(error)}
          </p>
        )}
      </form>
    </main>
  );
}
