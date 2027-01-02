import { useState, type CSSProperties } from "react";
import type { Amount } from "../../../api/tokens";
import { formatCost, formatDay, formatMonth, formatTokens } from "../../../format";
import { text } from "../../../i18n";
import styles from "./DayMap.module.css";

/** Besides the one of a day when nothing was used. */
const LEVELS = [1, 2, 3, 4];
/** A label takes the width of about this many weeks. */
const WEEKS_OF_LABEL = 3;

interface DayMapProps {
  used: (Amount & { day: string })[];
  /** How many to show, up to today. */
  days: number;
  now: number;
}

/** A square for each day and a column for each week, darker or lighter by the tokens. */
export function DayMap({ used, days, now }: DayMapProps) {
  const [pointed, setPointed] = useState<string | null>(null);
  const today = new Date(now);
  const first = new Date(today.getFullYear(), today.getMonth(), today.getDate() - days + 1);
  const dates = Array.from(
    { length: days },
    (_, index) => new Date(first.getFullYear(), first.getMonth(), first.getDate() + index),
  );
  const amounts = new Map(used.map(({ day, ...amount }) => [day, amount]));
  const amountOf = (date: Date) => amounts.get(dayKey(date));
  const best = dates.reduce((best, date) =>
    (amountOf(date)?.tokens ?? 0) > (amountOf(best)?.tokens ?? 0) ? date : best,
  );
  const most = amountOf(best)?.tokens ?? 0;
  const weeks = Math.ceil((first.getDay() + days) / 7);
  const shown = dates.find((date) => dayKey(date) === pointed);
  const peak = text.mostUsedDay(formatDay(best), formatTokens(most));

  return (
    <div className={styles.map} style={{ "--weeks": weeks } as CSSProperties}>
      <h3 className={styles.title}>{text.tokensPerDay}</h3>
      <div className={styles.months} aria-hidden>
        {monthLabels(dates, first.getDay()).map(({ week, label }) => (
          <span key={week} style={{ gridColumn: week + 1 }}>
            {label}
          </span>
        ))}
      </div>
      <div
        className={styles.days}
        role="img"
        aria-label={`${text.tokensPerDay}. ${peak}`}
        onPointerLeave={() => setPointed(null)}
      >
        {dates.map((date, index) => (
          <span
            key={dayKey(date)}
            className={styles.day}
            data-level={levelOf(amountOf(date)?.tokens ?? 0, most)}
            // The others follow it.
            style={index === 0 ? { gridRow: date.getDay() + 1 } : undefined}
            onPointerEnter={() => setPointed(dayKey(date))}
          />
        ))}
      </div>
      <div className={styles.bottom}>
        <span className={styles.words}>{shown ? describe(shown, amountOf(shown)) : peak}</span>
        <span className={styles.scale} aria-hidden>
          {text.less}
          {[0, ...LEVELS].map((level) => (
            <i key={level} className={styles.day} data-level={level} />
          ))}
          {text.more}
        </span>
      </div>
    </div>
  );
}

function describe(date: Date, amount: Amount | undefined) {
  const day = formatDay(date);
  return amount
    ? `${day}: ${formatTokens(amount.tokens)}, ${formatCost(amount.cost)}`
    : `${day}: ${text.nothingUsed}`;
}

function levelOf(tokens: number, most: number) {
  return most > 0 ? Math.ceil((tokens / most) * LEVELS.length) : 0;
}

/** The same way as Rust writes it, in the time zone of the computer. */
function dayKey(date: Date) {
  const two = (number: number) => String(number).padStart(2, "0");
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** Over the week where each month starts, if the next one leaves room for it. */
function monthLabels(dates: Date[], offset: number) {
  const starts = dates.flatMap((date, index) =>
    index === 0 || date.getDate() === 1
      ? { week: Math.floor((offset + index) / 7), label: formatMonth(date) }
      : [],
  );
  return starts.filter(({ week }, index) => {
    const next = starts[index + 1];
    return !next || next.week - week >= WEEKS_OF_LABEL;
  });
}
