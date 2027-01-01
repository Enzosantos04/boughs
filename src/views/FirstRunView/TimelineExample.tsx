import type { Session, SessionStatus } from "../../api/sessions";
import { LaneDrawing } from "../../components/Timeline/LaneDrawing";
import { placeLine, type Scale } from "../../components/Timeline/layout";
import { LoopDrawing } from "../../components/Timeline/LoopDrawing";
import { formatTime, statusSentence } from "../../format";
import { useSessionColors } from "../../hooks/useSessionColors";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n";
import styles from "./TimelineExample.module.css";

const MINUTE = 60_000;
/** Any day at 09:00. Only the times are shown. */
const START = new Date(2026, 0, 1, 9).getTime();
const LENGTH = 80;
const NOW = START + LENGTH * MINUTE;
const NARROW = 1000;
const TICKS = [0, 20, 40, 60];

const TOP = 76;
const SHIPPING_Y = 124;
const SEARCH_Y = 220;
const TRUNK_Y = 296;
const LOOP_Y = 344;

/** Each change has the minute it happened at. */
const SHIPPING = session(1, "Shipping by ZIP code", 14, [
  [17, "Working"],
  [42.5, "Done"],
  [56.5, "Working"],
  [78, "NeedsYou"],
]);
const SEARCH = session(2, "Product search", 42, [
  [45, "Working"],
  [61, "Done"],
  [64, "Working"],
]);
const DISCOUNTS = session(
  0,
  "Discount codes",
  4,
  [
    [7.5, "Working"],
    [16.5, "Done"],
    [18, "Working"],
    [26.5, "Done"],
    [30, "Stopped"],
  ],
  30,
);

/** Made-up sessions, with the same drawing as the real ones. */
export function TimelineExample() {
  const [ref, size] = useSize<HTMLDivElement>();

  return (
    <section ref={ref} className={styles.example}>
      {size && <Drawing width={size.width} height={size.height} />}
    </section>
  );
}

function Drawing({ width, height }: { width: number; height: number }) {
  const colorOf = useSessionColors();
  // In a narrow window, the texts need the room of the margin.
  const left = Math.round(width < NARROW ? width * 0.05 : width * 0.11);
  const nowX = Math.round(width * 0.64);
  const toX = (time: number) => nowX - ((NOW - time) / (LENGTH * MINUTE)) * (nowX - left);
  const ticks = TICKS.map((minute) => START + minute * MINUTE).map((time) => ({
    time,
    x: Math.round(toX(time)),
  }));
  const scale: Scale = { left: 0, nowX, toX, ticks };
  const shipping = { ...placeLine(SHIPPING, scale), y: SHIPPING_Y };
  const search = { ...placeLine(SEARCH, scale), y: SEARCH_Y };
  const discounts = { ...placeLine(DISCOUNTS, scale), y: LOOP_Y };
  const bottom = height - 16;
  const thickHintX = shipping.startX + 30;
  const thinHintX = shipping.working[0].to + 28;

  return (
    <>
      <h2 className={styles.heading} style={{ left }}>
        {text.howToRead}
        <span className={styles.muted}>{text.example}</span>
      </h2>
      <svg className={styles.drawing} width={width} height={height} aria-hidden>
        {ticks.map(({ x, time }) => (
          <line key={time} className={styles.grid} x1={x} x2={x} y1={TOP} y2={bottom} />
        ))}
        <line className={styles.nowLine} x1={nowX} x2={nowX} y1={TOP} y2={bottom} />
        <path className={styles.trunk} d={`M0 ${TRUNK_Y}H${nowX}`} />
        <LoopDrawing loop={discounts} trunkY={TRUNK_Y} size="roomy" />
        <g style={colorOf(SHIPPING)}>
          <LaneDrawing lane={shipping} originY={TRUNK_Y} size="roomy" highlighted />
        </g>
        <g style={colorOf(SEARCH)}>
          <LaneDrawing lane={search} originY={TRUNK_Y} size="roomy" highlighted={false} />
        </g>
      </svg>

      {ticks.map(({ x, time }) => (
        <span key={time} className={styles.time} style={{ left: x + 6 }}>
          {formatTime(time)}
        </span>
      ))}
      <span className={`${styles.time} ${styles.now}`} style={{ left: nowX + 8 }}>
        {text.now(formatTime(NOW))}
      </span>
      <strong className={styles.label} style={{ left: 14, top: TRUNK_Y - 28 }}>
        main
      </strong>

      <span className={styles.name} style={{ left: shipping.startX + 30, top: SHIPPING_Y - 30 }}>
        {SHIPPING.prompt}
      </span>
      <span
        className={`${styles.hint} ${styles.thickHint}`}
        style={{ left: thickHintX, top: SHIPPING_Y + 12, maxWidth: thinHintX - thickHintX - 8 }}
      >
        {text.thickLine}
      </span>
      <span className={styles.hint} style={{ left: thinHintX, top: SHIPPING_Y + 12 }}>
        {text.thinLine}
      </span>
      <span className={styles.hint} style={{ left: shipping.startX + 14, top: TRUNK_Y - 32 }}>
        {text.startsFrom}
      </span>

      <span className={styles.name} style={{ left: search.startX + 30, top: SEARCH_Y - 30 }}>
        {SEARCH.prompt}
      </span>
      <span className={styles.files} style={{ left: search.startX + 30, top: SEARCH_Y + 11 }}>
        {text.fileCount(4)}
        <span className={styles.added}>+96</span>
        <span className={styles.removed}>−7</span>
      </span>

      <span className={styles.hint} style={{ left: discounts.startX + 34, top: LOOP_Y + 10 }}>
        {DISCOUNTS.prompt}
      </span>
      <span className={styles.hint} style={{ left: discounts.endX + 18, top: TRUNK_Y + 14 }}>
        {text.mergesBack}
      </span>

      <div className={styles.side} style={{ left: nowX + 22 }}>
        <div className={styles.card}>
          <strong>{statusSentence(SHIPPING, NOW)}</strong>
          <code>{text.exampleRequest}</code>
        </div>
        <p className={styles.explanation}>{text.exampleHint}</p>
        <div className={styles.activity}>
          <span>{text.status.Working}</span>
          <code className={styles.muted}>Update(src/components/SearchBar.tsx)</code>
        </div>
      </div>
    </>
  );
}

/** `place` is the order in which they started. */
function session(
  place: number,
  prompt: string,
  createdAt: number,
  changes: [minute: number, status: SessionStatus][],
  mergedAt?: number,
): Session {
  const at = (minute: number) => new Date(START + minute * MINUTE).toISOString();
  const merged = mergedAt === undefined ? null : at(mergedAt);
  return {
    id: prompt,
    agent: { kind: "claude", name: "Claude Code", supported: true },
    prompt,
    repoPath: "",
    worktree: null,
    status: changes[changes.length - 1][1],
    createdAt: at(createdAt),
    endedAt: merged,
    mergedAt: merged,
    changes: changes.map(([minute, status]) => ({ status, at: at(minute) })),
    activity: null,
    failure: null,
    parentId: null,
    subagents: [],
    awaitingTerminal: false,
    place,
  };
}
