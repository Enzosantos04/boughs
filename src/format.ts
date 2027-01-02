import type { Activity, Session } from "./api/sessions";
import type { AppError, ErrorDetails } from "./api/errors";
import { locale, text } from "./i18n";

const timeFormat = new Intl.DateTimeFormat("en", {
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});
/** In the language of the app, not of the system. */
export function formatDay(date: Date) {
  return date.toLocaleDateString(locale, { month: "short", day: "numeric" });
}

/** With the year. */
export function formatDate(date: Date) {
  return date.toLocaleDateString(locale, { month: "short", day: "numeric", year: "numeric" });
}

export function formatMonth(date: Date) {
  return date.toLocaleDateString(locale, { month: "short" });
}

export function formatCount(count: number) {
  return count.toLocaleString(locale);
}

/** Short, such as "49.4M". */
export function formatTokens(tokens: number) {
  return tokens.toLocaleString(locale, { notation: "compact", maximumFractionDigits: 1 });
}

/** In dollars, which is how the agents charge. */
export function formatCost(dollars: number): string {
  if (dollars > 0 && dollars < 0.01) return `< ${formatCost(0.01)}`;
  return dollars.toLocaleString(locale, { style: "currency", currency: "USD" });
}

/** In the units of the system, where 1 GB has 1000 MB. */
export function formatSize(bytes: number) {
  const units = ["KB", "MB", "GB"];
  let size = bytes / 1000;
  let unit = 0;
  while (size >= 999.5 && unit < units.length - 1) {
    size /= 1000;
    unit += 1;
  }
  const digits = size < 10 ? 1 : 0;
  return `${size.toLocaleString(locale, { maximumFractionDigits: digits })} ${units[unit]}`;
}

/** Errors from Rust say which one they are, to be shown in other languages. */
export function errorMessage(error: unknown) {
  if (!isAppError(error)) return String(error);
  const translate = text.errors[error.kind] as ((detail: unknown) => string) | undefined;
  return translate?.(error.detail) ?? error.message;
}

export function isAppError(error: unknown): error is AppError<keyof ErrorDetails> {
  return typeof error === "object" && error !== null && "kind" in error;
}

export function formatTime(date: Date | number) {
  return timeFormat.format(date);
}

/** Adds the day when it is not today. */
export function formatMoment(iso: string) {
  const date = new Date(iso);
  const time = formatTime(date);
  return date.toDateString() === new Date().toDateString()
    ? time
    : `${time}, ${formatDay(date)}`;
}

/** When a project was last opened. */
export function openedSentence(iso: string, now: number) {
  const date = new Date(iso);
  const yesterday = new Date(now);
  yesterday.setDate(yesterday.getDate() - 1);
  if (date.toDateString() === new Date(now).toDateString()) return text.openedAt(formatTime(date));
  if (date.toDateString() === yesterday.toDateString()) return text.openedYesterday;
  return text.openedOn(formatDay(date));
}

/** Counts midnights, not periods of 24 hours. */
export function daysAgo(iso: string, now: number) {
  const midnight = (time: number | string) => new Date(time).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(now) - midnight(iso)) / 86_400_000);
  if (days <= 0) return text.today;
  return days === 1 ? text.yesterday : text.daysAgo(days);
}

/** `null` for less than a minute. */
export function formatDuration(milliseconds: number) {
  const minutes = Math.floor(milliseconds / 60_000);
  if (minutes < 1) return null;
  if (minutes < 60) return text.minutes(minutes);
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? text.hours(hours) : text.days(Math.floor(hours / 24));
}

/** The two largest units, such as "4h 28m". Rounds up, so it never says zero. */
export function formatRemaining(milliseconds: number) {
  const minutes = Math.max(1, Math.ceil(milliseconds / 60_000));
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours}h ${minutes % 60}m` : `${Math.floor(hours / 24)}d ${hours % 24}h`;
}

/** Length of a usage limit. */
export function formatLimit(minutes: number) {
  const hours = Math.round(minutes / 60);
  return hours < 24 ? text.limitHours(hours) : text.limitDays(Math.round(hours / 24));
}

export function folderName(path: string) {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/** `null` for the root of a disk. */
export function folderAbove(path: string) {
  const trimmed = path.replace(/[\\/]+$/, "");
  const end = Math.max(trimmed.lastIndexOf("/"), trimmed.lastIndexOf("\\"));
  // `C:\`, `/` and the server of `\\server\folder`.
  if (end < 0 || /^\\\\[^\\]*\\[^\\]*$/.test(trimmed)) return null;
  const folder = trimmed.slice(0, end);
  return folder === "" || /^[a-z]:$/i.test(folder) ? path.slice(0, end + 1) : folder;
}

/** Git always uses `/`. */
export function fileName(path: string) {
  return path.slice(path.lastIndexOf("/") + 1);
}

/** Empty for a file in the root of the repository. */
export function parentFolder(path: string) {
  return path.slice(0, Math.max(0, path.lastIndexOf("/")));
}

/** Whether the agent may still be changing files. */
export function isBusy({ status }: Session) {
  return status === "Starting" || status === "Working" || status === "NeedsYou";
}

/** How many sessions that it started are at work. One that waits for its own is too. */
export function helpersAtWork(id: string, sessions: Session[]): number {
  return sessions.filter(
    (session) =>
      session.parentId === id && (isBusy(session) || helpersAtWork(session.id, sessions) > 0),
  ).length;
}

/** How the sessions that one started are, such as "2 working, 1 finished". */
export function groupSummary(started: Session[], sessions: Session[]) {
  const count = (matches: (session: Session) => boolean) => started.filter(matches).length;
  const hasHelpers = ({ id }: Session) => helpersAtWork(id, sessions) > 0;
  const counts: [number, (count: number) => string][] = [
    [
      count(
        (session) =>
          session.status === "Starting" ||
          session.status === "Working" ||
          (session.status === "Done" && hasHelpers(session)),
      ),
      text.workingCount,
    ],
    [count(({ status }) => status === "NeedsYou"), text.needsYouCount],
    [count(({ status }) => status === "Failed"), text.failedCount],
    [
      count(
        (session) => session.status === "Done" && !session.mergedAt && !hasHelpers(session),
      ),
      text.finishedCount,
    ],
    [count(({ status, mergedAt }) => status === "Stopped" && !mergedAt), text.endedCount],
    [count(({ mergedAt }) => mergedAt !== null), text.mergedInGroup],
  ];
  return counts.flatMap(([total, label]) => (total > 0 ? label(total) : [])).join(", ");
}

/** The first line of the prompt names the session. */
export function sessionTitle({
  prompt,
  worktree,
}: {
  prompt: string | null;
  worktree: { branch: string } | null;
}) {
  return prompt?.split("\n", 1)[0] ?? worktree?.branch ?? text.untitled;
}

/** Status in words, with how long it has been that way when it matters. */
export function statusSentence(
  { status, changes, endedAt, mergedAt }: Session,
  now: number,
) {
  if (mergedAt) return text.mergedAt(formatMoment(mergedAt));
  const since = changes.at(-1)?.at;
  const duration = since ? formatDuration(now - Date.parse(since)) : null;
  switch (status) {
    case "NeedsYou":
      return duration ? text.waitingOnYouFor(duration) : text.waitingOnYou;
    case "Done":
      return duration ? text.finishedAgo(duration) : text.finishedNow;
    case "Failed":
      return duration ? text.failedAgo(duration) : text.failedNow;
    case "Stopped":
      return endedAt ? text.endedAt(formatMoment(endedAt)) : text.status.Stopped;
    default:
      return text.status[status];
  }
}

/** What a session that needs the user is asking for. */
export function requestSentence({ tool, detail }: Activity) {
  switch (tool) {
    case "AskUserQuestion":
      return detail ?? text.status.NeedsYou;
    case "ExitPlanMode":
      return text.wantsPlanReview;
    case "Bash":
    case "PowerShell":
      return detail ? text.wantsToRun(detail) : text.wantsToUse(tool);
    case "Edit":
    case "Write":
    case "NotebookEdit":
      return detail ? text.wantsToEdit(detail) : text.wantsToUse(tool);
    default:
      return text.wantsToUse(toolCall({ tool, detail }));
  }
}

/** The way Claude Code writes it in the terminal. The tools of Boughs go by their short name. */
export function toolCall({ tool, detail }: Activity) {
  const name = tool.replace(/^mcp__boughs__/, "");
  return detail ? `${name}(${detail})` : name;
}

export function failureSentence(code: string | null) {
  return (code && text.failures[code]) || text.unknownFailure;
}
