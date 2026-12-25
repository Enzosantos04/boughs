import { useEffect, useRef, type ReactNode } from "react";
import type { Session } from "../../api/sessions";
import {
  failureSentence,
  formatMoment,
  formatTime,
  requestSentence,
  sessionTitle,
  statusSentence,
  toolCall,
} from "../../format";
import { useDiff } from "../../hooks/useDiff";
import { useNow } from "../../hooks/useNow";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n/en";
import { shortcutLabels } from "../../platform";
import { Button } from "../Button/Button";
import { LineCounts } from "../ChangedFiles/LineCounts";
import { computeLayout, type Lane, type Loop, type TimelineLayout } from "./layout";
import { MergedMenu } from "./MergedMenu";
import styles from "./Timeline.module.css";

/** From the right edge to where a merge would bring the open session back to the trunk. */
const RETURN_MARGIN = 36;
/** A loop with less than this has no room for its name. */
const MIN_LOOP_LABEL = 110;

interface TimelineProps {
  /** Oldest first. */
  sessions: Session[];
  /** Branch new sessions start from. `null` if it could not be read. */
  branch: string | null;
  openId: string | null;
  /** Whether the open session shows its diff, to be merged. */
  reviewing: boolean;
  /** Shows where a new session would start, while the user describes it. */
  composing: boolean;
  onToggle: (id: string) => void;
  onViewDiff: (id: string) => void;
  onResume: (id: string) => void;
  /** Session being resumed. */
  resumingId: string | null;
  /** Terminal or diff of the open session. */
  children: ReactNode;
}

export function Timeline({
  sessions,
  branch,
  openId,
  reviewing,
  composing,
  onToggle,
  onViewDiff,
  onResume,
  resumingId,
  children,
}: TimelineProps) {
  const now = useNow();
  const [scrollRef, size] = useSize<HTMLDivElement>();
  const layout = size && computeLayout({ sessions, openId, now, ...size });
  const merged = sessions.filter(({ mergedAt }) => mergedAt);
  const returning = reviewing && openId !== null;

  return (
    <div
      className={styles.timeline}
      data-composing={composing || undefined}
      data-returning={returning || undefined}
    >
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
            <Drawing layout={layout} width={size.width} openId={openId} returning={returning} />
            {layout.lanes.map((lane) => (
              <LaneRow
                key={lane.session.id}
                lane={lane}
                layout={layout}
                now={now}
                branch={branch}
                open={lane.session.id === openId}
                returning={returning}
                onToggle={onToggle}
              />
            ))}
            {!layout.compact &&
              layout.lanes.map(({ session, y }) => {
                const { id, status } = session;
                if (status === "Done") {
                  return (
                    <ViewDiff
                      key={id}
                      session={session}
                      top={y}
                      disabled={composing}
                      onViewDiff={onViewDiff}
                    />
                  );
                }
                return (
                  status === "Stopped" && (
                    <Button
                      key={id}
                      className={styles.laneAction}
                      style={{ top: y }}
                      disabled={resumingId !== null || composing}
                      onClick={() => onResume(id)}
                    >
                      {id === resumingId ? text.resuming : text.resume}
                    </Button>
                  )
                );
              })}
            {layout.loops.map((loop) => (
              <LoopRow
                key={loop.session.id}
                loop={loop}
                layout={layout}
                disabled={composing}
                onOpen={onToggle}
              />
            ))}
            {merged.length > 0 && !layout.panel && !composing && (
              <MergedMenu
                sessions={merged}
                left={layout.nowX + 14}
                top={layout.trunkY}
                onOpen={onToggle}
              />
            )}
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
  returning,
  onToggle,
}: {
  lane: Lane;
  layout: TimelineLayout;
  now: number;
  branch: string | null;
  open: boolean;
  returning: boolean;
  onToggle: (id: string) => void;
}) {
  const { session, y, height, startX, titleWidth } = lane;
  const { worktree, status, mergedAt } = session;
  const title = sessionTitle(session);
  const files = useDiff(session).data?.files ?? [];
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
              {files.length > 0 ? (
                <>
                  <span className={styles.fileCount}>{text.fileCount(files.length)}</span>
                  <LineCounts
                    added={files.reduce((total, { added }) => total + added, 0)}
                    removed={files.reduce((total, { removed }) => total + removed, 0)}
                  />
                </>
              ) : (
                worktree.branch
              )}
              {otherBase && ` ${text.from(otherBase)}`}
            </span>
          )}
        </>
      )}
      {open && returning && worktree ? (
        <span className={styles.returns} style={{ left: nowX + 24 }}>
          {titleWidth === null ? title : text.returnsWhenMerged(worktree.baseBranch)}
        </span>
      ) : compact ? (
        <span className={styles.compactDetails} style={{ left: nowX + 14 }}>
          <span className={styles.title}>
            {titleWidth === null ? title : statusSentence(session, now)}
          </span>
          <span className={styles.status}>
            {open && titleWidth !== null
              ? `${text.collapse} ${shortcutLabels.collapse}`
              : mergedAt
                ? text.merged
                : text.status[status]}
          </span>
        </span>
      ) : (
        <span className={styles.details} style={{ left: nowX + 14 }}>
          {titleWidth === null && <span className={styles.title}>{title}</span>}
          <span className={styles.status}>{statusSentence(session, now)}</span>
          <Explanation session={session} changed={files.length > 0} />
        </span>
      )}
    </button>
  );
}

/** Hidden while there is nothing to see. */
function ViewDiff({
  session,
  top,
  disabled,
  onViewDiff,
}: {
  session: Session;
  top: number;
  disabled: boolean;
  onViewDiff: (id: string) => void;
}) {
  const { data: diff } = useDiff(session);
  if (!diff || diff.files.length === 0) return null;
  return (
    <Button
      className={styles.laneAction}
      style={{ top }}
      disabled={disabled}
      onClick={() => onViewDiff(session.id)}
    >
      {text.viewDiff}
    </Button>
  );
}

/** The clickable area of a merged session, with its name if it fits. */
function LoopRow({
  loop: { session, y, startX, endX },
  layout: { trunkY, compact },
  disabled,
  onOpen,
}: {
  loop: Loop;
  layout: TimelineLayout;
  disabled: boolean;
  onOpen: (id: string) => void;
}) {
  const title = sessionTitle(session);
  const time = session.mergedAt && text.mergedAtLabel(formatMoment(session.mergedAt));
  const width = endX - startX;
  return (
    <button
      type="button"
      className={styles.loop}
      aria-label={`${title}, ${time}`}
      title={`${title}, ${time}`}
      disabled={disabled}
      style={{
        left: startX,
        width: Math.max(width, 12),
        top: Math.max(trunkY + 12, y - 12),
        height: compact ? 24 : 44,
      }}
      onClick={() => onOpen(session.id)}
    >
      {!compact && width >= MIN_LOOP_LABEL && (
        <>
          <span className={styles.title}>{title}</span>
          {width >= 2 * MIN_LOOP_LABEL && <span className={styles.mergedAt}>{time}</span>}
        </>
      )}
    </button>
  );
}

/** What the session does or waits for, under its status. */
function Explanation({
  session: { status, activity, failure, worktree },
  changed,
}: {
  session: Session;
  /** Whether it has something to merge. */
  changed: boolean;
}) {
  switch (status) {
    case "Done":
      return (
        changed &&
        worktree && (
          <span className={styles.muted}>{text.readyToMerge(worktree.baseBranch)}</span>
        )
      );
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
  layout: { height, nowX, trunkY, compact, lanes, loops, ticks, panel },
  width,
  openId,
  returning,
}: {
  layout: TimelineLayout;
  width: number;
  openId: string | null;
  returning: boolean;
}) {
  const curve = compact ? 16 : 26;
  const dot = compact ? 7 : 10;
  const thickness = compact ? 6 : 9;
  const returnX = width - RETURN_MARGIN;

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
          <g
            key={session.id}
            data-status={session.status}
            data-merged={session.mergedAt ? true : undefined}
          >
            <path className={styles.line} d={path} />
            {open && returning && (
              <path
                className={styles.returning}
                d={`M${endX + 15} ${y}H${returnX - curve}Q${returnX} ${y} ${returnX} ${y + curve}V${trunkY - 14}`}
              />
            )}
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
      {returning && (
        <>
          <path className={styles.trunkAhead} d={`M${nowX + 6} ${trunkY}H${returnX - 12}`} />
          <circle className={styles.returnPoint} cx={returnX} cy={trunkY} r={9} />
        </>
      )}
      {loops.map((loop) => (
        <LoopDrawing key={loop.session.id} loop={loop} trunkY={trunkY} compact={compact} />
      ))}
    </svg>
  );
}

function LoopDrawing({
  loop: { y, startX, endX, startVisible, working },
  trunkY,
  compact,
}: {
  loop: Loop;
  trunkY: number;
  compact: boolean;
}) {
  const radius = Math.min(compact ? 14 : 26, (endX - startX) / 2);
  const thickness = compact ? 5 : 7;
  const from = startVisible ? startX + radius : 0;
  const to = endX - radius;
  const start = startVisible
    ? `M${startX} ${trunkY}V${y - radius}Q${startX} ${y} ${from} ${y}`
    : `M0 ${y}`;
  return (
    <g className={styles.loopDrawing}>
      <path className={styles.line} d={`${start}H${to}Q${endX} ${y} ${endX} ${y - radius}V${trunkY}`} />
      {working.map((part, index) => {
        const partStart = Math.max(part.from, from) + thickness / 2;
        const partEnd = Math.min(part.to, to) - thickness / 2;
        if (partEnd <= partStart) return null;
        return (
          <path
            key={index}
            className={styles.working}
            strokeWidth={thickness}
            d={`M${partStart} ${y}H${partEnd}`}
          />
        );
      })}
      {startVisible && <circle className={styles.loopStart} cx={startX} cy={trunkY} r={7} />}
      <circle className={styles.end} cx={endX} cy={trunkY} r={compact ? 8 : 10} />
    </g>
  );
}
