import { useState } from "react";
import type { AgentKind } from "../../../api/agents";
import type { TokenReport } from "../../../api/tokens";
import { IconButton } from "../../../components/IconButton/IconButton";
import { Segmented } from "../../../components/Segmented/Segmented";
import { Row, Section } from "../../../components/SettingsLayout/SettingsLayout";
import { errorMessage, formatCost, formatMoment, formatTokens } from "../../../format";
import { useTokenReport } from "../../../hooks/useTokens";
import { text } from "../../../i18n";
import { DayMap } from "./DayMap";
import { Figures } from "./Figures";
import { TokenMix } from "./TokenMix";
import styles from "./TokensSection.module.css";
import { TokensRanking } from "./TokensRanking";

const PERIODS = { month: 30, quarter: 90, year: 365 };
type Period = keyof typeof PERIODS;

/** What the agents used on this computer, and what it would cost in the API. */
export function TokensSection({ now }: { now: number }) {
  const [agent, setAgent] = useState<AgentKind | "all">("all");
  const [period, setPeriod] = useState<Period>("month");
  const days = PERIODS[period];
  const { data, error, isFetching, dataUpdatedAt, refetch } = useTokenReport(
    agent === "all" ? null : agent,
    days,
  );
  const isEmpty = data?.total.tokens === 0;

  return (
    <>
      <Section
        title={text.tokensAndCost}
        aside={
          data && (
            <>
              {isFetching
                ? text.readingTokens
                : text.updatedAt(formatMoment(new Date(dataUpdatedAt).toISOString()))}
              <IconButton icon="reload" label={text.readAgain} onClick={() => void refetch()} />
            </>
          )
        }
        note={data && !isEmpty && <Notes report={data} />}
        isBare
      >
        {data && data.knownAgents.length > 0 && (
          <div className={styles.filters}>
            {data.knownAgents.length > 1 && (
              <Segmented
                label={text.agent}
                options={[
                  { value: "all", label: text.allAgents },
                  ...data.knownAgents.map((value) => ({ value, label: text.agentNames[value] })),
                ]}
                value={agent}
                onChange={setAgent}
              />
            )}
            <Segmented
              label={text.period}
              options={(["month", "quarter", "year"] as const).map((value) => ({
                value,
                label: text.tokenPeriods[value],
              }))}
              value={period}
              onChange={setPeriod}
            />
          </div>
        )}
        <div className={styles.card}>
          {error && (
            <p role="alert" className={styles.error}>
              {errorMessage(error)}
            </p>
          )}
          {!data && !error && <Row label={text.readingTokens} hint={text.readingTokensHint} />}
          {isEmpty && <Row label={text.noTokens} hint={text.noTokensHint} />}
          {data && !isEmpty && (
            <>
              <Figures figures={figuresOf(data)} />
              <div className={styles.charts}>
                <DayMap used={data.days} days={days} now={now} />
                <TokenMix mix={data.mix} />
              </div>
            </>
          )}
        </div>
      </Section>
      {data && !isEmpty && <TokensRanking report={data} hasAgents={agent === "all"} />}
    </>
  );
}

function figuresOf({ total, mix, days }: TokenReport) {
  const prompt = total.tokens - mix.output.tokens;
  // Rounds down: it only says 100% if everything came from the cache.
  const cached = prompt > 0 ? Math.floor((mix.cacheRead.tokens / prompt) * 100) : 0;
  return [
    { label: text.totalTokens, value: formatTokens(total.tokens) },
    { label: text.estimatedCost, value: formatCost(total.cost) },
    { label: text.activeDays, value: String(days.length) },
    { label: text.fromCache, value: `${cached}%`, hint: text.fromCacheHint },
  ];
}

function Notes({ report }: { report: TokenReport }) {
  const unknown = report.models.filter(({ hasPrice }) => !hasPrice).map(({ model }) => model);
  return (
    <>
      {text.costNote}
      {unknown.length > 0 && ` ${text.withoutPrice(unknown.join(", "))}`}
    </>
  );
}
