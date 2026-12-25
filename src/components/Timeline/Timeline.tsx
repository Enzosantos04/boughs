import { useEffect, useRef, type ReactNode } from "react";
import type { Session } from "../../api/sessions";
import { formatMoment, formatTime, sessionTitle } from "../../format";
import { useNow } from "../../hooks/useNow";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n/en";
import { shortcutLabels } from "../../platform";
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
  /** Terminal of the open session. */
  children: ReactNode;
}

export function Timeline({
  sessions,
  branch,
  openId,
  composing,
  onToggle,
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
                branch={branch}
                open={lane.session.id === openId}
                onToggle={onToggle}
              />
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
  branch,
  open,
  onToggle,
}: {
  lane: Lane;
  layout: TimelineLayout;
  branch: string | null;
  open: boolean;
  onToggle: (id: string) => void;
}) {
  const { session, y, height, startX, titleWidth } = lane;
  const { worktree, endedAt } = session;
  const title = sessionTitle(session);
  const status = endedAt ? text.ended : text.running;
  const otherBase = worktree && worktree.baseBranch !== branch ? worktree.baseBranch : null;

  return (
    <button
      type="button"
      className={styles.lane}
      data-ended={endedAt ? true : undefined}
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
          {worktree && (
            <span className={styles.below} style={{ left: startX + 34, maxWidth: titleWidth }}>
              {worktree.branch}
              {otherBase && ` ${text.from(otherBase)}`}
            </span>
          )}
        </>
      )}
      {compact ? (
        <span className={styles.compactDetails} style={{ left: nowX + 24 }}>
          <span className={styles.title}>{title}</span>
          <span className={styles.status}>
            {open ? `${text.collapse} ${shortcutLabels.collapse}` : status}
          </span>
        </span>
      ) : (
        <span className={styles.details} style={{ left: nowX + 24 }}>
          {titleWidth === null && <span className={styles.title}>{title}</span>}
          <span className={styles.status}>
            {endedAt ? text.endedAt(formatMoment(endedAt)) : text.running}
          </span>
          {!endedAt && (
            <span className={styles.muted}>{text.startedAt(formatMoment(session.createdAt))}</span>
          )}
        </span>
      )}
    </button>
  );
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

  return (
    <svg className={styles.drawing} width={width} height={height} aria-hidden>
      {ticks.map(({ x, time }) => (
        <line key={time} className={styles.grid} x1={x} x2={x} y1={0} y2={height} />
      ))}
      <line className={styles.nowLine} x1={nowX} x2={nowX} y1={0} y2={height} />
      <line className={styles.trunk} x1={0} x2={nowX} y1={trunkY} y2={trunkY} />
      {lanes.map(({ session, y, startX, endX, startVisible }) => {
        const open = session.id === openId;
        const radius = Math.min(curve, endX - startX);
        const path = startVisible
          ? `M${startX} ${trunkY}V${y + radius}Q${startX} ${y} ${startX + radius} ${y}H${endX}`
          : `M0 ${y}H${endX}`;
        return (
          <g key={session.id} data-ended={session.endedAt ? true : undefined}>
            <path className={styles.line} d={path} />
            {startVisible && <circle className={styles.dot} cx={startX} cy={trunkY} r={7} />}
            {open && panel && !session.endedAt && (
              <line className={styles.openLine} x1={nowX} x2={nowX} y1={y} y2={panel.top} />
            )}
            <circle className={styles.end} cx={endX} cy={y} r={open ? 10 : dot} />
          </g>
        );
      })}
    </svg>
  );
}
