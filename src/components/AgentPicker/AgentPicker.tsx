import type { Agent, AgentKind } from "../../api/agents";
import { text } from "../../i18n/en";
import styles from "./AgentPicker.module.css";

interface AgentPickerProps {
  agents: Agent[];
  value: AgentKind | null;
  onChange: (kind: AgentKind) => void;
}

export function AgentPicker({ agents, value, onChange }: AgentPickerProps) {
  return (
    <fieldset className={styles.group}>
      <legend className={styles.legend}>{text.agent}</legend>
      {agents.map(({ kind, name, supported }) => (
        <label key={kind} className={styles.option}>
          <input
            type="radio"
            name="agent"
            value={kind}
            checked={kind === value}
            disabled={!supported}
            onChange={() => onChange(kind)}
          />
          {name}
          {!supported && <span className={styles.soon}>{text.comingSoon}</span>}
        </label>
      ))}
    </fieldset>
  );
}
