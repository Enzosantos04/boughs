/** What each error from Rust says about itself. */
export interface ErrorDetails {
  InvalidDirectory: string;
  AgentUnavailable: string;
  ProjectNotFound: undefined;
  /** How many sessions are open. */
  ProjectInUse: number;
  SessionsNotEnded: undefined;
  SessionNotFound: undefined;
  SessionClosed: undefined;
  SessionRunning: undefined;
  SessionOpen: undefined;
  FolderMissing: string;
  ExecutableNotFound: string;
  ClaudeOutdated: { found: string; minimum: string };
  ClaudeInstall: string;
  ClaudeVersion: string;
  NotARepository: string;
  EmptyRepository: undefined;
  DetachedHead: undefined;
  NoWorktree: undefined;
  AgentBusy: undefined;
  CommitMessageMissing: undefined;
  NothingToMerge: undefined;
  SessionDetached: undefined;
  SessionConflict: string[];
  WrongBranch: { current: string; base: string };
  UncommittedChanges: undefined;
  MergeInProgress: undefined;
  MergeConflict: { base: string; files: string[] };
  WorktreeHasChanges: undefined;
  WorktreeOnOtherBranch: undefined;
  PathMissing: string;
  PathRefused: string;
  PathUnreadable: string;
  ProgramRefused: string;
  NotAnImage: string;
  Git: string;
  Pty: string;
  Database: string;
  Update: string;
  ThemeFile: string;
  TerminalSettings: string;
  Internal: string;
}

export interface AppError<Kind extends keyof ErrorDetails> {
  kind: Kind;
  detail: ErrorDetails[Kind];
  /** In English. */
  message: string;
}
