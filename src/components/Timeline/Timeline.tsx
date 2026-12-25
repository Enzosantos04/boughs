import { useEffect, useRef, type ReactNode } from "react";
import type { Session } from "../../api/sessions";
import {
  failureSentence,
  formatTime,
  requestSentence,
  sessionTitle,
  statusSentence,
  toolCall,
} from "../../format";
import { useNow } from "../../hooks/useNow";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n/en";
import { shortcutLabels } from "../../platform";
import { Button } from "../Button/Button";
import { computeLayout, type Lane, type TimelineLayout } from "./layout";
import styles from "./Timeline.module.css";

interface TimelineProps {
  /** Oldest first. */
  sessions: Session[];
  /** Branch new sessions start from. `null` if it could not be read. */
  branch: string | null;
  openId: string | null;
  /** Shows where a new session would start, while the user describes it. */
  composing: boolean;
  onToggle: (id: string) => void;
  onResume: (id: string) => void;
  /** Session being resumed. */
  resumingId: string | null;
  /** Terminal of the open session. */
  children: ReactNode;
}

export function Timeline({
  sessions,
  branch,
  openId,
  composing,
  onToggle,
  onResume,
  resumingId,
  children,
}: TimelineProps) {
  const now = useNow();
  const [scrollRef, size] = useSize<HTMLDivElement>();
  const layout = size && computeLayout({ sessions, openId, now, ...size });

  return (
    <div className={styles.timeline} data-composing={composing || undefined}>
      <div className={styles.axis}>
        {layout?.ticks.map(({ x, time }) => (
          <span key={time} style={{ left: x + 6 }}>
            {formatTime(time)}
          </span>
        ))}
        {layout && (
          <span className={styles.now} style={{ left: layout.nowX + 8 }}>
            {text.now(formatTime(now))}
          </span>
        )}
      </div>
      <div ref={scrollRef} className={styles.scroll}>
        {layout && size && (
          <div className={styles.canvas} style={{ height: layout.height }}>
            <Drawing layout={layout} width={size.width} openId={openId} />
            {layout.lanes.map((lane) => (
              <LaneRow
                key={lane.session.id}
                lane={lane}
                layout={layout}
                now={now}
                branch={branch}
                open={lane.session.id === openId}
                onToggle={onToggle}
              />
            ))}
            {!layout.compact &&
              layout.lanes
                .filter(({ session }) => session.status === "Stopped")
                .map(({ session: { id }, y }) => (
                  <Button
                    key={id}
                    className={styles.resume}
                    style={{ top: y }}
                    disabled={resumingId !== null || composing}
                    onClick={() => onResume(id)}
                  >
                    {id === resumingId ? text.resuming : text.resume}
                  </Button>
                ))}
            {layout.panel && <Panel {...layout.panel}>{children}</Panel>}
            {branch && (
              <span className={styles.trunkName} style={{ top: layout.trunkY - 30 }}>
                {branch}
              </span>
            )}
            {composing && <StartingPoint layout={layout} branch={branch} />}
          </div>
        )}
      </div>
    </div>
  );
}

function LaneRow({
  lane,
  layout: { nowX, compact },
  now,
  branch,
  open,
  onToggle,
}: {
  lane: Lane;
  layout: TimelineLayout;
  now: number;
  branch: string | null;
  open: boolean;
  onToggle: (id: string) => void;
}) {
  const { session, y, height, startX, titleWidth } = lane;
  const { worktree, status } = session;
  const title = sessionTitle(session);
  const otherBase = worktree && worktree.baseBranch !== branch ? worktree.baseBranch : null;

  return (
    <button
      type="button"
      className={styles.lane}
      data-status={status}
      data-open={open || undefined}
      aria-expanded={open}
      style={{ top: y - height / 2, height }}
      onClick={() => onToggle(session.id)}
    >
      {titleWidth !== null && (
        <>
          <span className={styles.above} style={{ left: startX + 34, maxWidth: titleWidth }}>
            {title}
          </span>
          {worktree && !compact && (
            <span className={styles.below} style={{ left: startX + 34, maxWidth: titleWidth }}>
              {worktree.branch}
              {otherBase && ` ${text.from(otherBase)}`}
            </span>
          )}
        </>
      )}
      {compact ? (
        <span className={styles.compactDetails} style={{ left: nowX + 14 }}>
          <span className={styles.title}>
            {titleWidth === null ? title : statusSentence(session, now)}
          </span>
          <span className={styles.status}>
            {open && titleWidth !== null
              ? `${text.collapse} ${shortcutLabels.collapse}`
              : text.status[status]}
          </span>
        </span>
      ) : (
        <span className={styles.details} style={{ left: nowX + 14 }}>
          {titleWidth === null && <span className={styles.title}>{title}</span>}
          <span className={styles.status}>{statusSentence(session, now)}</span>
          <Explanation session={session} />
        </span>
      )}
    </button>
  );
}

/** What the session does or waits for, under its status. */
function Explanation({ session: { status, activity, failure } }: { session: Session }) {
  switch (status) {
    case "Starting":
      return <span className={styles.muted}>{text.mayBeWaiting}</span>;
    case "Working":
      return activity && <span className={styles.activity}>{toolCall(activity)}</span>;
    case "NeedsYou":
      return (
        <span className={styles.ask}>
          {activity && <span className={styles.request}>{requestSentence(activity)}</span>}
          <span className={styles.action}>{text.openAndReply}</span>
        </span>
      );
    case "Failed":
      return (
        <span className={styles.ask}>
          <span className={styles.reason}>{failureSentence(failure)}</span>
          <span className={styles.action}>{text.openTerminal}</span>
        </span>
      );
    case "Stopped":
      return <span className={styles.muted}>{text.canResume}</span>;
    default:
      return null;
  }
}

function Panel({ top, height, children }: { top: number; height: number; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  // With many sessions, the panel may open outside the visible area.
  useEffect(() => ref.current?.scrollIntoView({ block: "nearest" }), []);
  return (
    <div ref={ref} className={styles.panel} style={{ top, height }}>
      {children}
    </div>
  );
}

function StartingPoint({
  layout: { nowX, trunkY },
  branch,
}: {
  layout: TimelineLayout;
  branch: string | null;
}) {
  return (
    <>
      <span className={styles.startStem} style={{ left: nowX - 1, top: trunkY - 72 }} />
      <span className={styles.startDot} style={{ left: nowX, top: trunkY }} />
      {branch && (
        <span className={styles.startLabel} style={{ left: nowX + 24, top: trunkY }}>
          {text.startsHere(branch)}
        </span>
      )}
    </>
  );
}

function Drawing({
  layout: { height, nowX, trunkY, compact, lanes, ticks, panel },
  width,
  openId,
}: {
  layout: TimelineLayout;
  width: number;
  openId: string | null;
}) {
  const curve = compact ? 16 : 26;
  const dot = compact ? 7 : 10;
  const thickness = compact ? 6 : 9;

  return (
    <svg className={styles.drawing} width={width} height={height} aria-hidden>
      {ticks.map(({ x, time }) => (
        <line key={time} className={styles.grid} x1={x} x2={x} y1={0} y2={height} />
      ))}
      <line className={styles.nowLine} x1={nowX} x2={nowX} y1={0} y2={height} />
      <line className={styles.trunk} x1={0} x2={nowX} y1={trunkY} y2={trunkY} />
      {lanes.map(({ session, y, startX, endX, startVisible, working, statusX }) => {
        const open = session.id === openId;
        const radius = Math.min(curve, endX - startX);
        const curveEnd = startVisible ? startX + radius : 0;
        const path = startVisible
          ? `M${startX} ${trunkY}V${y + radius}Q${startX} ${y} ${startX + radius} ${y}H${endX}`
          : `M0 ${y}H${endX}`;
        return (
          <g key={session.id} data-status={session.status}>
            <path className={styles.line} d={path} />
            {session.status === "Failed" && (
              <path className={styles.failedLine} d={`M${Math.max(statusX, curveEnd)} ${y}H${endX}`} />
            )}
            {working.map(({ from, to }, index) => {
              // The round ends go past the points by half the thickness.
              const start = Math.max(from, curveEnd) + thickness / 2;
              if (to <= curveEnd) return null;
              return (
                <path
                  key={index}
                  className={styles.working}
                  strokeWidth={thickness}
                  d={`M${start} ${y}H${Math.max(start + 0.01, to - thickness / 2)}`}
                />
              );
            })}
            {startVisible && <circle className={styles.dot} cx={startX} cy={trunkY} r={7} />}
            {open && panel && !session.endedAt && (
              <line className={styles.openLine} x1={nowX} x2={nowX} y1={y} y2={panel.top} />
            )}
            <circle className={styles.end} cx={endX} cy={y} r={open ? 10 : dot} />
            {session.status === "Failed" && (
              <path
                className={styles.cross}
                d={`M${endX - 3} ${y - 3}l6 6m0 -6l-6 6`}
              />
            )}
          </g>
        );
      })}
    </svg>
  );
}
