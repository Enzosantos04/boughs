import { useLayoutEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import type { AgentKind } from "../../api/agents";
import { useAgents } from "../../hooks/useAgents";
import { useCreateSession } from "../../hooks/useCreateSession";
import { useOpenProject } from "../../hooks/useOpenProject";
import { useProject } from "../../hooks/useProject";
import { useSaveSettings, useSettings } from "../../hooks/useSettings";
import { errorMessage } from "../../format";
import { text } from "../../i18n";
import { AgentPicker } from "../AgentPicker/AgentPicker";
import { Button } from "../Button/Button";
import { InstallClaude } from "../InstallClaude/InstallClaude";
import { Segmented } from "../Segmented/Segmented";
import styles from "./NewSessionDialog.module.css";

interface NewSessionDialogProps {
  projectPath: string;
  onCreated: (id: string) => void;
  onClose: () => void;
}

export function NewSessionDialog({ projectPath, onCreated, onClose }: NewSessionDialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const promptRef = useRef<HTMLTextAreaElement>(null);
  const { data: agents = [], error: agentsError } = useAgents();
  const createSession = useCreateSession();
  const openProject = useOpenProject();
  const { data: project } = useProject(projectPath);
  const settings = useSettings();
  const { separateCopy } = settings;
  const saveSettings = useSaveSettings();
  const [chosenAgent, setChosenAgent] = useState<AgentKind | null>(null);
  const [prompt, setPrompt] = useState("");

  const agent = chosenAgent ?? agents.find(({ supported }) => supported)?.kind ?? null;
  const error = createSession.error ?? openProject.error ?? agentsError ?? saveSettings.error;
  const pending = createSession.isPending;

  // Closing it while it is still on the page gives the focus back to where it was.
  useLayoutEffect(() => {
    const dialog = ref.current;
    dialog?.showModal();
    promptRef.current?.focus();
    return () => dialog?.close();
  }, []);

  function start(event: FormEvent) {
    event.preventDefault();
    if (!agent || pending) return;
    createSession.mutate({ agent, prompt, repoPath: projectPath, separateCopy }, { onSuccess: onCreated });
  }

  function submitWithShortcut(event: KeyboardEvent<HTMLTextAreaElement>) {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    event.currentTarget.form?.requestSubmit();
  }

  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      aria-labelledby="new-session-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!pending) onClose();
      }}
    >
      <form className={styles.form} onSubmit={start}>
        <header className={styles.header}>
          <h1 id="new-session-title" className={styles.title}>
            {text.newSession}
          </h1>
          <Button variant="quiet" disabled={pending} onClick={onClose}>
            {text.escToCancel}
          </Button>
        </header>
        <textarea
          ref={promptRef}
          className={styles.prompt}
          aria-label={text.promptLabel}
          placeholder={text.promptPlaceholder}
          value={prompt}
          onChange={(event) => setPrompt(event.target.value)}
          onKeyDown={submitWithShortcut}
        />
        <AgentPicker agents={agents} value={agent} onChange={setChosenAgent} />
        {project?.branch === null && !project.canStartGit ? (
          <p className={styles.hint}>{text.plainFolderHint}</p>
        ) : (
          <div className={styles.place}>
            <Segmented
              label={text.whereToWork}
              options={[
                { value: "folder", label: text.inFolder },
                { value: "copy", label: text.inCopy },
              ]}
              value={separateCopy ? "copy" : "folder"}
              // The next session starts with the last choice.
              onChange={(place) =>
                saveSettings.mutate({ ...settings, separateCopy: place === "copy" })
              }
            />
            <p className={styles.hint}>{separateCopy ? text.inCopyHint : text.inFolderHint}</p>
          </div>
        )}
        {project?.canStartGit && <p className={styles.hint}>{text.startsGitHint}</p>}
        {error && (
          <p role="alert" className={styles.error}>
            {errorMessage(error)}
          </p>
        )}
        <InstallClaude
          className={styles.install}
          error={createSession.error}
          onInstalled={createSession.reset}
        />
        <footer className={styles.footer}>
          <span className={styles.path} title={projectPath}>
            {projectPath}
          </span>
          <Button
            variant="quiet"
            disabled={pending || openProject.isPending}
            onClick={() => openProject.mutate(undefined)}
          >
            {text.change}
          </Button>
          <Button type="submit" variant="primary" className={styles.submit} disabled={!agent || pending}>
            {pending ? text.starting : text.startSession}
          </Button>
        </footer>
      </form>
    </dialog>
  );
}
