import { useState, type ReactNode } from "react";
import type { AgentKind } from "../../../api/agents";
import type { Amount, TokenReport } from "../../../api/tokens";
import { ClaudeIcon, CodexIcon } from "../../../components/BrandIcon/BrandIcon";
import { Segmented } from "../../../components/Segmented/Segmented";
import { Section } from "../../../components/SettingsLayout/SettingsLayout";
import { folderName, formatCost, formatTokens } from "../../../format";
import { text } from "../../../i18n";
import styles from "./TokensRanking.module.css";

/** The others go together in the last row. */
const LARGEST = 6;

type View = "models" | "projects" | "agents";

interface Entry extends Amount {
  key: string;
  name: string;
  icon?: ReactNode;
  /** Goes after the name. */
  detail?: string;
  /** What the name does not say in full. */
  title?: string;
  hasPrice?: boolean;
}

interface TokensRankingProps {
  report: TokenReport;
  /** Whether it is about more than one. */
  hasAgents: boolean;
}

/** The models, projects or agents that used the most. */
export function TokensRanking({ report, hasAgents }: TokensRankingProps) {
  const [chosen, setChosen] = useState<View>("models");
  const views: View[] = hasAgents ? ["models", "projects", "agents"] : ["models", "projects"];
  const view = views.includes(chosen) ? chosen : "models";
  const entries = entriesOf(report, view);
  // A single one takes the same space as the row that replaces it.
  const shown = entries.length <= LARGEST + 1 ? entries : entries.slice(0, LARGEST);
  const others = entries.slice(shown.length);
  const most = Math.max(...entries.map(({ cost }) => cost));

  return (
    <Section
      title={text.whereTokensWent}
      aside={
        <Segmented
          label={text.whereTokensWent}
          options={views.map((value) => ({ value, label: text.tokenViews[value] }))}
          value={view}
          onChange={setChosen}
        />
      }
    >
      <ul className={styles.list}>
        {shown.map(({ key, name, icon, detail, title, tokens, cost, hasPrice = true }) => (
          <li key={key} className={styles.row}>
            <span className={styles.name} title={title}>
              {icon}
              <span className={styles.words}>{name}</span>
              {detail && <span className={styles.detail}>{detail}</span>}
            </span>
            <span className={styles.bar} aria-hidden>
              {cost > 0 && <span style={{ width: `${(cost / most) * 100}%` }} />}
            </span>
            <span className={styles.tokens}>{formatTokens(tokens)}</span>
            <span className={styles.cost}>{hasPrice ? formatCost(cost) : text.noPrice}</span>
          </li>
        ))}
        {others.length > 0 && (
          <li className={styles.row}>
            <span className={styles.detail}>{text.otherEntries(others.length)}</span>
            <span />
            <span className={styles.tokens}>{formatTokens(sum(others, "tokens"))}</span>
            <span className={styles.cost}>{formatCost(sum(others, "cost"))}</span>
          </li>
        )}
      </ul>
    </Section>
  );
}

function entriesOf(report: TokenReport, view: View): Entry[] {
  switch (view) {
    case "models":
      return report.models.map((used) => ({
        ...used,
        key: `${used.agent} ${used.model}`,
        name: used.model,
        icon: <AgentIcon agent={used.agent} />,
      }));
    case "projects":
      return report.projects.map((used) => ({
        ...used,
        key: used.path,
        name: folderName(used.path) || text.unknownFolder,
        title: used.path,
      }));
    case "agents":
      return report.agents.map((used) => ({
        ...used,
        key: used.agent,
        name: text.agentNames[used.agent],
        icon: <AgentIcon agent={used.agent} />,
        detail: text.conversations(used.conversations),
      }));
  }
}

function AgentIcon({ agent }: { agent: AgentKind }) {
  if (agent === "claude") return <ClaudeIcon className={styles.icon} />;
  return agent === "codex" ? <CodexIcon className={styles.icon} /> : null;
}

function sum(entries: Entry[], field: keyof Amount) {
  return entries.reduce((total, entry) => total + entry[field], 0);
}
