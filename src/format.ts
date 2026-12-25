import type { Session } from "./api/sessions";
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

export function folderName(path: string) {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/** The first line of the prompt names the session. */
export function sessionTitle({ prompt, worktree }: Session) {
  return prompt?.split("\n", 1)[0] ?? worktree?.branch ?? text.untitled;
}
