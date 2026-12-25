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
  const [repoPath, setRepoPath] = useState<string | null>(null);

  const agent = chosenAgent ?? agents.find(({ supported }) => supported)?.kind ?? null;
  const error = createSession.error ?? agentsError;

  async function chooseFolder() {
    const folder = await pickFolder();
    if (folder) setRepoPath(folder);
  }

  function start(event: FormEvent) {
    event.preventDefault();
    if (agent && repoPath) createSession.mutate({ agent, repoPath });
  }

  return (
    <div className={styles.view}>
      <form className={styles.form} onSubmit={start}>
        <h1 className={styles.title}>Nova sessão</h1>
        <AgentPicker agents={agents} value={agent} onChange={setChosenAgent} />
        <div>
          <p className={styles.label}>Pasta</p>
          <div className={styles.folder}>
            <span className={styles.path} title={repoPath ?? undefined}>
              {repoPath ?? "Nenhuma pasta escolhida"}
            </span>
            <Button onClick={() => void chooseFolder()}>{repoPath ? "Trocar" : "Escolher"}</Button>
          </div>
          <p className={styles.hint}>
            Precisa ser um repositório git. A sessão trabalha em uma cópia separada, a partir do
            último commit da branch atual.
          </p>
        </div>
        <Button
          type="submit"
          variant="primary"
          disabled={!agent || !repoPath || createSession.isPending}
        >
          {createSession.isPending ? "Iniciando…" : "Iniciar sessão"}
        </Button>
        {error && (
          <p role="alert" className={styles.error}>
            {String(error)}
          </p>
        )}
      </form>
    </div>
  );
}
