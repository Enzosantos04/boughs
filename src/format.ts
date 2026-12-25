import type { Activity, Session } from "./api/sessions";
import { text } from "./i18n/en";

const timeFormat = new Intl.DateTimeFormat("en", {
  hour: "2-digit",
  minute: "2-digit",
  hourCycle: "h23",
});
const dayFormat = new Intl.DateTimeFormat("en", { month: "short", day: "numeric" });

export function formatTime(date: Date | number) {
  return timeFormat.format(date);
}

/** Adds the day when it is not today. */
export function formatMoment(iso: string) {
  const date = new Date(iso);
  const time = formatTime(date);
  return date.toDateString() === new Date().toDateString()
    ? time
    : `${time}, ${dayFormat.format(date)}`;
}

/** When a project was last opened. */
export function openedSentence(iso: string, now: number) {
  const date = new Date(iso);
  const yesterday = new Date(now);
  yesterday.setDate(yesterday.getDate() - 1);
  if (date.toDateString() === new Date(now).toDateString()) return text.openedAt(formatTime(date));
  if (date.toDateString() === yesterday.toDateString()) return text.openedYesterday;
  return text.openedOn(dayFormat.format(date));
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

/** The first line of the prompt names the session. */
export function sessionTitle({ prompt, worktree }: Session) {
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

/** The way Claude Code writes it in the terminal. */
export function toolCall({ tool, detail }: Activity) {
  return detail ? `${tool}(${detail})` : tool;
}

export function failureSentence(code: string | null) {
  return (code && text.failures[code]) || text.unknownFailure;
}
