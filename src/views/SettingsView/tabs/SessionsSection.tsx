import { Section } from "../../../components/SettingsLayout/SettingsLayout";
import { formatCount, formatDate, formatRemaining } from "../../../format";
import { useSessionTotals } from "../../../hooks/useTokens";
import { text } from "../../../i18n";
import { Figures } from "./Figures";

/** What the sessions of Boughs did. Nothing before the first one. */
export function SessionsSection() {
  const { data } = useSessionTotals();
  if (!data?.since) return null;
  const { sessions, workedSeconds, merged, since } = data;
  return (
    <Section title={text.boughsSessions} aside={text.since(formatDate(new Date(since)))}>
      <Figures
        figures={[
          { label: text.sessionsStarted, value: formatCount(sessions) },
          {
            label: text.timeWorked,
            value: workedSeconds > 0 ? formatRemaining(workedSeconds * 1000) : "0m",
            hint: text.timeWorkedHint,
          },
          { label: text.sessionsMerged, value: formatCount(merged) },
        ]}
      />
    </Section>
  );
}
