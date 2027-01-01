import type { CSSProperties, ReactNode } from "react";
import type { Session, SessionStatus } from "../../api/sessions";
import { Logo } from "../../components/BrandIcon/BrandIcon";
import { Legend } from "../../components/Legend/Legend";
import { LaneDrawing } from "../../components/Timeline/LaneDrawing";
import { placeLine, type Scale } from "../../components/Timeline/layout";
import { LoopDrawing } from "../../components/Timeline/LoopDrawing";
import { UsageMeter } from "../../components/UsageMeter/UsageMeter";
import { formatTime, statusSentence } from "../../format";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n";
import { shortcutLabels } from "../../platform";
import { sessionVariables, themeVariables, type Theme } from "../../theme/themes";
import styles from "./ThemePreview.module.css";

const MINUTE = 60_000;
/** Any day at midnight. Only the times are shown. */
const START = new Date(2026, 0, 1).getTime();
const LENGTH = 102;
const NOW = START + LENGTH * MINUTE;
const TICKS = [0, 20, 40, 60, 80];
/** Between two lines, for the texts above and below them. */
const MIN_PITCH = 56;
const CURVE = 16;

interface Example {
  name: keyof typeof text.exampleSessions;
  session: Session;
  files?: [count: number, added: number, removed: number];
  /** What the agent is doing. */
  activity?: string;
}

/** Oldest first. Each change has the minute it happened at. */
const EXAMPLES: Example[] = [
  {
    name: "coupon",
    files: [5, 164, 6],
    session: session("coupon", 12, [
      [14, "Working"],
      [32, "Done"],
      [35, "Working"],
      [59, "Done"],
      [63, "Working"],
      [84, "Done"],
    ]),
  },
  {
    name: "login",
    files: [2, 31, 4],
    session: session(
      "login",
      24,
      [
        [26, "Working"],
        [42, "Done"],
        [44, "Working"],
        [54, "Stopped"],
      ],
      { endedAt: 60 },
    ),
  },
  {
    name: "shipping",
    files: [6, 214, 38],
    session: session("shipping", 48, [
      [50, "Working"],
      [66, "Done"],
      [69, "Working"],
      [100, "NeedsYou"],
    ]),
  },
  {
    name: "search",
    files: [4, 96, 7],
    activity: "Update(src/components/SearchBar.tsx)",
    session: session("search", 60, [
      [62, "Working"],
      [79, "Done"],
      [83, "Working"],
    ]),
  },
  {
    name: "email",
    activity: "Read(src/emails/order-shipped.tsx)",
    session: session("email", 70, [[72, "Working"]]),
  },
];
/** With less room, one of each kind. */
const FEWER = EXAMPLES.filter(({ name }) => ["login", "shipping", "search"].includes(name));
const CART = session(
  "cart",
  6,
  [
    [8, "Working"],
    [21, "Done"],
    [24, "Working"],
    [36, "Done"],
  ],
  { endedAt: 42, mergedAt: 42 },
);

/** Made-up sessions in the colors of the theme, with the same drawing as the real ones. */
export function ThemePreview({ theme }: { theme: Theme }) {
  const [ref, size] = useSize<HTMLDivElement>();

  return (
    <div
      className={styles.preview}
      style={themeVariables(theme)}
      role="img"
      aria-label={text.themePreview}
    >
      <header className={styles.bar}>
        <span className={styles.windowButtons} />
        <Logo className={styles.logo} />
        <strong>Boughs</strong>
        <span className={styles.project}>storefront</span>
        <span className={styles.button}>
          {text.newSession}
          <span className={styles.muted}>{shortcutLabels.newSession}</span>
        </span>
      </header>
      <div ref={ref} className={styles.canvas}>
        {size && <Drawing theme={theme} width={size.width} height={size.height} />}
      </div>
      {/* The real one repeats right under it, and it is not for clicking. */}
      <footer className={styles.footer} inert>
        <Legend />
        <UsageMeter />
      </footer>
    </div>
  );
}

function Drawing({ theme, width, height }: { theme: Theme; width: number; height: number }) {
  const left = 28;
  const nowX = Math.round(width - Math.min(280, Math.max(200, width * 0.32)));
  const toX = (time: number) => nowX - ((NOW - time) / (LENGTH * MINUTE)) * (nowX - left);
  const ticks = TICKS.map((minute) => START + minute * MINUTE).map((time) => ({
    time,
    x: Math.round(toX(time)),
  }));
  const scale: Scale = { left: 0, nowX, toX, ticks };

  const isTall = height >= 440;
  const trunkY = height - (isTall ? 88 : 62);
  const first = isTall ? 84 : 62;
  const room = trunkY - (isTall ? 73 : 42) - first;
  const examples = room / (EXAMPLES.length - 1) >= MIN_PITCH ? EXAMPLES : FEWER;
  const pitch = room / (examples.length - 1);
  const lanes = examples.map(({ session, ...example }, index) => ({
    ...example,
    line: { ...placeLine(session, scale), y: Math.round(first + index * pitch) },
    colors: theme.lineColors === "perSession" ? sessionVariables(theme, index) : undefined,
  }));
  const cart = { ...placeLine(CART, scale), y: trunkY + (isTall ? 42 : 28) };

  return (
    <>
      <svg className={styles.drawing} width={width} height={height}>
        {ticks.map(({ x, time }) => (
          <line key={time} className={styles.grid} x1={x} x2={x} y1={28} y2={height} />
        ))}
        <line className={styles.nowLine} x1={nowX} x2={nowX} y1={28} y2={height} />
        <path className={styles.trunk} d={`M0 ${trunkY}H${nowX}`} />
        <LoopDrawing loop={cart} trunkY={trunkY} size="compact" />
        {lanes.map(({ name, line, colors }) => (
          <g key={name} style={colors as CSSProperties}>
            <LaneDrawing lane={line} originY={trunkY} size="compact" highlighted={false} />
          </g>
        ))}
      </svg>

      {ticks.map(({ x, time }) => (
        <span key={time} className={styles.time} style={{ left: x + 4 }}>
          {formatTime(time)}
        </span>
      ))}
      <span className={styles.time} data-now style={{ left: nowX + 6 }}>
        {text.now(formatTime(NOW))}
      </span>

      {lanes.map(({ name, line, files }) => (
        <div
          key={name}
          className={styles.lane}
          data-status={line.session.status}
          style={{
            left: line.startX + CURVE + 6,
            top: line.y,
            width: nowX - line.startX - CURVE - 12,
          }}
        >
          <span className={styles.name}>{text.exampleSessions[name]}</span>
          {files && (
            <span className={styles.files}>
              {text.fileCount(files[0])}
              <span className={styles.added}>+{files[1]}</span>
              <span className={styles.removed}>−{files[2]}</span>
            </span>
          )}
        </div>
      ))}
      <span className={styles.loop} style={{ left: cart.startX + CURVE, top: cart.y + 7 }}>
        {text.exampleSessions.cart}
      </span>
      <span className={styles.loop} style={{ left: cart.endX + 8, top: cart.y - 12 }}>
        {text.mergedAtLabel(formatTime(Date.parse(CART.mergedAt!)))}
      </span>

      {lanes.map(({ name, line, activity }) => (
        <Details
          key={name}
          session={line.session}
          activity={activity}
          isShort={!isTall}
          style={{ left: nowX + 10, top: line.y }}
        />
      ))}
      <div className={styles.diff} style={{ left: nowX + 18 }}>
        <code data-kind="removed">- return sum;</code>
        <code data-kind="added">+ return sum - coupon;</code>
      </div>
    </>
  );
}

/** To the right of a line: what the session is doing or needs. */
function Details({
  session,
  activity,
  isShort,
  style,
}: {
  session: Session;
  activity?: string;
  /** Leaves out the second line of text. */
  isShort: boolean;
  style: CSSProperties;
}) {
  // Without the day, which is not today.
  const status = session.endedAt
    ? text.endedAt(formatTime(Date.parse(session.endedAt)))
    : statusSentence(session, NOW);
  const more = (hint: ReactNode) => !isShort && hint;
  switch (session.status) {
    case "NeedsYou":
      return (
        <div className={styles.details} data-card style={style}>
          <strong>{status}</strong>
          {more(<code>{text.wantsToRun("npm test shipping")}</code>)}
          <span className={styles.button} data-primary>
            {text.openAndReply}
          </span>
        </div>
      );
    case "Working":
      return (
        <div className={styles.details} style={style}>
          <span>{status}</span>
          {more(<code className={styles.muted}>{activity}</code>)}
        </div>
      );
    default:
      return (
        <div className={styles.details} data-action style={style}>
          <span className={styles.muted}>{status}</span>
          {more(
            <span className={styles.muted}>
              {session.status === "Done" ? text.readyToMerge("main") : text.canResume}
            </span>,
          )}
          <span className={styles.button}>
            {session.status === "Done" ? text.viewDiff : text.resume}
          </span>
        </div>
      );
  }
}

function session(
  id: string,
  createdAt: number,
  changes: [minute: number, status: SessionStatus][],
  { endedAt, mergedAt }: { endedAt?: number; mergedAt?: number } = {},
): Session {
  const at = (minute: number) => new Date(START + minute * MINUTE).toISOString();
  return {
    id,
    agent: { kind: "claude", name: "Claude Code", supported: true },
    prompt: null,
    repoPath: "",
    worktree: null,
    status: changes[changes.length - 1][1],
    createdAt: at(createdAt),
    endedAt: endedAt === undefined ? null : at(endedAt),
    mergedAt: mergedAt === undefined ? null : at(mergedAt),
    changes: changes.map(([minute, status]) => ({ status, at: at(minute) })),
    activity: null,
    failure: null,
    parentId: null,
    subagents: [],
    awaitingTerminal: false,
    place: 0,
  };
}
