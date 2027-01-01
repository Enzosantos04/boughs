import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import type { Session } from "../../api/sessions";
import {
  failureSentence,
  formatMoment,
  formatTime,
  helpersAtWork,
  requestSentence,
  sessionTitle,
  groupSummary,
  statusSentence,
  toolCall,
} from "../../format";
import { useDiff } from "../../hooks/useDiff";
import { useIsNew } from "../../hooks/useIsNew";
import { useNow } from "../../hooks/useNow";
import { useSessionColors } from "../../hooks/useSessionColors";
import { useSettings } from "../../hooks/useSettings";
import { useSize } from "../../hooks/useSize";
import { text } from "../../i18n";
import { Button } from "../Button/Button";
import { LineCounts } from "../ChangedFiles/LineCounts";
import { GroupTree } from "./GroupTree";
import { LaneDrawing } from "./LaneDrawing";
import {
  computeLayout,
  TREE_INDENT,
  type Lane,
  type Loop,
  type TimelineLayout,
} from "./layout";
import { LoopDrawing } from "./LoopDrawing";
import { MergedMenu } from "./MergedMenu";
import { isSubagent, sessionIdOf, withSubagents } from "./subagents";
import { useGlide } from "./useGlide";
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
  /** The folder has no git, and sessions work right in it. */
  isPlain: boolean;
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
  /** Terminal or diff of the open session. It stays while the view moves back. */
  children: ReactNode;
}

export function Timeline({
  sessions,
  branch,
  isPlain,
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
  const { timelineRange: range, appearance } = useSettings();
  const colorOf = useSessionColors(sessions);
  const rows = withSubagents(sessions);
  const helpers = (id: string) => helpersAtWork(id, rows);
  // A subagent shows in the terminal of its session.
  const toggleRow = (id: string) => {
    if (sessionIdOf(id) === id || sessionIdOf(id) !== openId) onToggle(sessionIdOf(id));
  };
  const layout = useGlide(
    size && computeLayout({ sessions: rows, openId, range, now, appearance, ...size }),
  );
  const isOpen = openId !== null;
  // The panel covers what goes past it.
  const right = isOpen && size && layout ? size.width - layout.open.namesEnd : 0;
  const merged = sessions.filter(({ mergedAt }) => mergedAt);
  // One that another session started goes back to it, not to the trunk, and one
  // without its own copy has nothing to merge.
  const returning =
    reviewing && sessions.some(({ id, parentId, worktree }) => id === openId && !parentId && worktree);

  return (
    <div
      className={styles.timeline}
      data-composing={composing || undefined}
      data-returning={returning || undefined}
      data-open={isOpen || undefined}
    >
      <div
        className={styles.view}
        style={isOpen && layout ? { transform: `translateX(${-layout.open.shift}px)` } : undefined}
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
            <div
              className={styles.canvas}
              style={{ height: layout.height, "--right": `${right}px` } as CSSProperties}
            >
              <Drawing
                layout={layout}
                width={size.width - right}
                openId={openId}
                returning={returning}
                helpers={helpers}
                colorOf={colorOf}
              />
              {layout.lanes.map((lane) => (
                <LaneRow
                  key={lane.session.id}
                  lane={lane}
                  layout={layout}
                  now={now}
                  branch={branch}
                  sessions={rows}
                  helpers={helpers(lane.session.id)}
                  started={startedBy(lane, layout.lanes)}
                  open={lane.session.id === openId}
                  isOpen={isOpen}
                  returning={returning}
                  onToggle={toggleRow}
                />
              ))}
              {layout.density !== "compact" &&
                !isOpen &&
                layout.lanes.map(({ session, y }) => {
                  const { id, status, mergedAt } = session;
                  if (mergedAt || isSubagent(session)) return null;
                  if (status === "Done" && helpers(id) === 0) {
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
              {merged.length > 0 && !composing && !returning && (
                <MergedMenu
                  sessions={merged}
                  left={layout.nowX + 14}
                  top={layout.trunkY}
                  onOpen={onToggle}
                />
              )}
              {(branch ?? isPlain) && (
                <span className={styles.trunkName} style={{ top: layout.trunkY - 30 }}>
                  {branch ?? text.withoutGit}
                </span>
              )}
              {composing && <StartingPoint layout={layout} branch={branch} isPlain={isPlain} />}
            </div>
          )}
        </div>
        {layout && children && (
          <section
            className={styles.panel}
            style={{ left: layout.open.namesEnd, width: layout.open.panelWidth }}
            inert={!isOpen}
          >
            {children}
          </section>
        )}
      </div>
    </div>
  );
}

/** The sessions with a line that leaves this one. */
function startedBy({ session: { id } }: Lane, lanes: Lane[]) {
  return lanes.flatMap(({ session }) => (session.parentId === id ? session : []));
}

function LaneRow({
  lane,
  layout: { nowX, density },
  now,
  branch,
  sessions,
  helpers,
  started,
  open,
  isOpen,
  returning,
  onToggle,
}: {
  lane: Lane;
  layout: TimelineLayout;
  now: number;
  branch: string | null;
  sessions: Session[];
  /** How many sessions that it started are at work. */
  helpers: number;
  /** The sessions that it started and that show under it. */
  started: Session[];
  open: boolean;
  /** Whether any session is open. */
  isOpen: boolean;
  returning: boolean;
  onToggle: (id: string) => void;
}) {
  const { session, y, height, startX, titleWidth, depth } = lane;
  const { worktree, status, mergedAt } = session;
  // Its turn is over, but it goes on when they finish.
  const waiting = status === "Done" && helpers > 0;
  const isNew = useIsNew(session.createdAt);
  const title = sessionTitle(session);
  const files = useDiff(session).data?.files ?? [];
  const ref = useRef<HTMLButtonElement>(null);
  // A new session opens by itself, and may be outside the visible area.
  useEffect(() => {
    // In newer browsers it returns a promise, which an effect must not return.
    if (open) void ref.current?.scrollIntoView({ block: "nearest" });
  }, [open]);
  const compact = density === "compact";
  const isHelper = depth > 0;
  const detailsX = nowX + 14 + (isOpen ? depth * TREE_INDENT : 0);
  const otherBase = worktree && worktree.baseBranch !== branch ? worktree.baseBranch : null;
  const branchFacts = worktree && density === "roomy" && (
    <>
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
      {/* In a group, the line already shows it. */}
      {otherBase && !isHelper && ` ${text.from(otherBase)}`}
    </>
  );

  return (
    <button
      ref={ref}
      type="button"
      className={styles.lane}
      data-status={status}
      data-merged={mergedAt ? true : undefined}
      data-helper={isHelper || undefined}
      data-leading={started.length > 0 || undefined}
      data-waiting={waiting || undefined}
      data-density={density}
      data-open={open || undefined}
      data-new={isNew || undefined}
      aria-expanded={open}
      style={{ top: y - height / 2, height }}
      onClick={() => onToggle(session.id)}
    >
      {titleWidth !== null && (
        <>
          <span className={styles.above} style={{ left: startX + 34, maxWidth: titleWidth }}>
            {title}
            {/* Under the line, the stem would go through it. */}
            {started.length > 0 && branchFacts && (
              <span className={styles.beside}>{branchFacts}</span>
            )}
          </span>
          {started.length === 0 && branchFacts && (
            <span className={styles.below} style={{ left: startX + 34, maxWidth: titleWidth }}>
              {branchFacts}
            </span>
          )}
        </>
      )}
      {open && returning && worktree ? (
        <span className={styles.returns} style={{ left: nowX + 24 }}>
          {title}
        </span>
      ) : compact ? (
        <span className={styles.compactDetails} style={{ left: detailsX }}>
          <span className={styles.title}>
            {title}
          </span>
          <span className={styles.status}>
            {mergedAt ? text.merged : waiting ? text.coordinating : text.status[status]}
          </span>
        </span>
      ) : (
        <span className={styles.details} style={{ left: detailsX }}>
          {titleWidth === null && <span className={styles.title}>{title}</span>}
          <span className={styles.status}>
            {waiting ? coordinatingSentence(started) : statusSentence(session, now)}
          </span>
          {waiting ? (
            // Its sessions are right under it, and the names get narrow.
            !isOpen && <span className={styles.muted}>{groupSummary(started, sessions)}</span>
          ) : (
            !(isOpen && isHelper) &&
            !mergedAt && <Explanation session={session} changed={files.length > 0} />
          )}
        </span>
      )}
    </button>
  );
}

function coordinatingSentence(started: Session[]) {
  return started.every(isSubagent)
    ? text.coordinatingSubagents(started.length)
    : text.coordinatingSessions(started.length);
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
  layout: { trunkY, density },
  disabled,
  onOpen,
}: {
  loop: Loop;
  layout: TimelineLayout;
  disabled: boolean;
  onOpen: (id: string) => void;
}) {
  const compact = density === "compact";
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
  session,
  changed,
}: {
  session: Session;
  /** Whether it has something to merge. */
  changed: boolean;
}) {
  const { status, activity, failure, worktree } = session;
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
      return (
        activity && (
          // Another element for each one, so that it comes in with an animation.
          <span key={toolCall(activity)} className={styles.activity}>
            {toolCall(activity)}
          </span>
        )
      );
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
      return isSubagent(session) ? null : <span className={styles.muted}>{text.canResume}</span>;
    default:
      return null;
  }
}

function StartingPoint({
  layout: { nowX, trunkY },
  branch,
  isPlain,
}: {
  layout: TimelineLayout;
  branch: string | null;
  isPlain: boolean;
}) {
  return (
    <>
      <span className={styles.startStem} style={{ left: nowX - 1, top: trunkY - 72 }} />
      <span className={styles.startDot} style={{ left: nowX, top: trunkY }} />
      {(branch ?? isPlain) && (
        <span className={styles.startLabel} style={{ left: nowX + 24, top: trunkY }}>
          {branch ? text.startsHere(branch) : text.startsInFolder}
        </span>
      )}
    </>
  );
}

function Drawing({
  layout: { height, nowX, trunkY, density, lanes, loops, ticks },
  width,
  openId,
  returning,
  helpers,
  colorOf,
}: {
  layout: TimelineLayout;
  width: number;
  openId: string | null;
  returning: boolean;
  /** How many sessions that one started are at work. */
  helpers: (id: string) => number;
  colorOf: ReturnType<typeof useSessionColors>;
}) {
  const size = density === "compact" ? "compact" : "roomy";
  const parents = new Set(lanes.map(({ session }) => session.parentId));
  // Lines that share a stem go over each other: the ones that ended stay below.
  const isActive = ({ session }: Lane) => Number(session.status !== "Stopped");
  const inOrder = [...lanes].sort((a, b) => a.depth - b.depth || isActive(a) - isActive(b));
  const returnX = width - RETURN_MARGIN;

  return (
    <svg className={styles.drawing} width={width} height={height} aria-hidden>
      {ticks.map(({ x, time }) => (
        <line key={time} className={styles.grid} x1={x} x2={x} y1={0} y2={height} />
      ))}
      <line className={styles.nowLine} x1={nowX} x2={nowX} y1={0} y2={height} />
      <line className={styles.trunk} x1={0} x2={nowX} y1={trunkY} y2={trunkY} />
      {openId !== null && (
        <g className={styles.tree}>
          <GroupTree
              lanes={lanes}
              nowX={nowX}
              openId={openId}
              helpers={helpers}
              colorOf={colorOf}
            />
        </g>
      )}
      {inOrder.map((lane) => {
        const { session, y, endX, depth } = lane;
        const open = session.id === openId;
        return (
          <g
            key={session.id}
            className={depth > 0 ? styles.helperLine : undefined}
            style={colorOf(session)}
          >
            {open && returning && (
              <path
                className={styles.returning}
                d={`M${endX + 15} ${y}H${returnX - 16}Q${returnX} ${y} ${returnX} ${y + 16}V${trunkY - 14}`}
              />
            )}
            <LaneDrawing
              lane={lane}
              originY={lane.originY}
              size={lane.size}
              highlighted={open}
              leading={parents.has(session.id)}
              waiting={session.status === "Done" && helpers(session.id) > 0}
            />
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
        <LoopDrawing key={loop.session.id} loop={loop} trunkY={trunkY} size={size} />
      ))}
    </svg>
  );
}
