use std::{
    env,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    domain::{
        agent::AgentKind,
        diff::{ChangedFile, Diff, DiffLine, FileDiff, Hunk},
        file::{FolderItem, FoundPath, OpenedPath, PathContent, PathKind, Unsupported},
        project::{Project, RecentProject, SuggestedProject},
        session::{
            Activity, SessionId, SessionOverview, SessionStatus, StatusChange, SubagentOverview,
            TerminalSize,
        },
        tokens::{AgentUse, Amount, ModelUse, SessionTotals, TokenReport},
        usage::Usage,
        worktree::{KeepReason, StoredWorktree, Worktree},
    },
    error::AppError,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentDto {
    kind: AgentKind,
    name: &'static str,
    supported: bool,
}

impl From<AgentKind> for AgentDto {
    fn from(kind: AgentKind) -> Self {
        Self {
            kind,
            name: kind.name(),
            supported: kind.is_supported(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDto {
    path: String,
    branch: Option<String>,
    can_start_git: bool,
}

impl From<Project> for ProjectDto {
    fn from(project: Project) -> Self {
        Self {
            path: project.path,
            branch: project.branch,
            can_start_git: project.can_start_git,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentProjectDto {
    path: String,
    /// The path as people write it, with `~` for the user's folder.
    short_path: String,
    branch: Option<String>,
    is_plain: bool,
    opened_at: String,
}

impl From<RecentProject> for RecentProjectDto {
    fn from(project: RecentProject) -> Self {
        Self {
            short_path: short_path(&project.path, env::home_dir().as_deref()),
            path: project.path,
            branch: project.branch,
            is_plain: project.is_plain,
            opened_at: project.opened_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedProjectDto {
    path: String,
    short_path: String,
    used_at: String,
}

impl From<SuggestedProject> for SuggestedProjectDto {
    fn from(project: SuggestedProject) -> Self {
        Self {
            short_path: short_path(&project.path, env::home_dir().as_deref()),
            path: project.path,
            used_at: project.used_at.to_rfc3339(),
        }
    }
}

fn short_path(path: &str, home: Option<&Path>) -> String {
    match home.map(|home| Path::new(path).strip_prefix(home)) {
        Some(Ok(rest)) => Path::new("~").join(rest).display().to_string(),
        _ => path.to_string(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    id: SessionId,
    agent: AgentDto,
    prompt: Option<String>,
    repo_path: String,
    worktree: Option<WorktreeDto>,
    status: SessionStatus,
    created_at: String,
    ended_at: Option<String>,
    merged_at: Option<String>,
    changes: Vec<StatusChangeDto>,
    activity: Option<ActivityDto>,
    failure: Option<String>,
    parent_id: Option<SessionId>,
    subagents: Vec<SubagentDto>,
    awaiting_terminal: bool,
    place: u32,
}

impl From<SessionOverview> for SessionDto {
    fn from(overview: SessionOverview) -> Self {
        let session = overview.session;
        let ended_at = session.ended_at().map(|at| at.to_rfc3339());
        Self {
            id: session.id,
            agent: session.agent.into(),
            prompt: session.prompt,
            repo_path: session.repo_path,
            worktree: session.worktree.map(Into::into),
            status: session.status,
            created_at: session.created_at.to_rfc3339(),
            ended_at,
            merged_at: session.merged_at.map(|at| at.to_rfc3339()),
            changes: overview.changes.into_iter().map(Into::into).collect(),
            activity: overview.activity.map(Into::into),
            failure: overview.failure,
            parent_id: session.parent_id,
            subagents: overview.subagents.into_iter().map(Into::into).collect(),
            awaiting_terminal: overview.awaiting_terminal,
            place: session.place,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentDto {
    id: String,
    parent_id: Option<String>,
    name: String,
    status: SessionStatus,
    changes: Vec<StatusChangeDto>,
    activity: Option<ActivityDto>,
}

impl From<SubagentOverview> for SubagentDto {
    fn from(subagent: SubagentOverview) -> Self {
        Self {
            id: subagent.id,
            parent_id: subagent.parent_id,
            name: subagent.name,
            status: subagent.status,
            changes: subagent.changes.into_iter().map(Into::into).collect(),
            activity: subagent.activity.map(Into::into),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusChangeDto {
    status: SessionStatus,
    at: String,
}

impl From<StatusChange> for StatusChangeDto {
    fn from(change: StatusChange) -> Self {
        Self {
            status: change.status,
            at: change.at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDto {
    tool: String,
    detail: Option<String>,
}

impl From<Activity> for ActivityDto {
    fn from(activity: Activity) -> Self {
        Self {
            tool: activity.tool,
            detail: activity.detail,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeDto {
    path: String,
    branch: String,
    base_branch: String,
}

impl From<Worktree> for WorktreeDto {
    fn from(worktree: Worktree) -> Self {
        Self {
            path: worktree.path,
            branch: worktree.branch,
            base_branch: worktree.base_branch,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeFolderDto {
    short_path: String,
}

impl WorktreeFolderDto {
    pub fn new(folder: &Path) -> Self {
        let home = env::home_dir();
        Self {
            short_path: short_path(&folder.to_string_lossy(), home.as_deref()),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredWorktreeDto {
    session_id: SessionId,
    prompt: Option<String>,
    repo_path: String,
    branch: Option<String>,
    /// Last thing that happened in the session.
    updated_at: String,
    merged: bool,
    /// In bytes.
    size: u64,
    kept: Option<KeepReason>,
}

impl From<StoredWorktree> for StoredWorktreeDto {
    fn from(
        StoredWorktree {
            session,
            size,
            kept,
        }: StoredWorktree,
    ) -> Self {
        Self {
            session_id: session.id,
            prompt: session.prompt,
            repo_path: session.repo_path,
            branch: session.worktree.map(|worktree| worktree.branch),
            updated_at: session.updated_at.to_rfc3339(),
            merged: session.merged_at.is_some(),
            size,
            kept,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffDto {
    files: Vec<ChangedFileDto>,
    uncommitted: bool,
}

impl From<Diff> for DiffDto {
    fn from(diff: Diff) -> Self {
        Self {
            files: diff.files.into_iter().map(Into::into).collect(),
            uncommitted: diff.uncommitted,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedFileDto {
    path: String,
    old_path: Option<String>,
    added: u32,
    removed: u32,
    binary: bool,
}

impl From<ChangedFile> for ChangedFileDto {
    fn from(file: ChangedFile) -> Self {
        Self {
            path: file.path,
            old_path: file.old_path,
            added: file.lines.map_or(0, |lines| lines.added),
            removed: file.lines.map_or(0, |lines| lines.removed),
            binary: file.lines.is_none(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiffDto {
    hunks: Vec<HunkDto>,
    truncated: bool,
}

impl From<FileDiff> for FileDiffDto {
    fn from(diff: FileDiff) -> Self {
        Self {
            hunks: diff.hunks.into_iter().map(Into::into).collect(),
            truncated: diff.truncated,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HunkDto {
    heading: String,
    lines: Vec<DiffLineDto>,
}

impl From<Hunk> for HunkDto {
    fn from(hunk: Hunk) -> Self {
        Self {
            heading: hunk.heading,
            lines: hunk.lines.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLineDto {
    old: Option<u32>,
    new: Option<u32>,
    text: String,
}

impl From<DiffLine> for DiffLineDto {
    fn from(line: DiffLine) -> Self {
        Self {
            old: line.old,
            new: line.new,
            text: line.text,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionExitDto {
    pub code: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct TerminalSizeDto {
    cols: u16,
    rows: u16,
}

impl From<TerminalSizeDto> for TerminalSize {
    /// A zero size breaks the PTY on Windows.
    fn from(size: TerminalSizeDto) -> Self {
        Self {
            cols: size.cols.max(1),
            rows: size.rows.max(1),
        }
    }
}

/// What Boughs needs to work.
#[derive(Debug, Serialize)]
pub struct ProgramsDto {
    pub claude: ProgramDto,
    pub git: ProgramDto,
}

#[derive(Debug, Serialize)]
pub struct ProgramDto {
    /// `None` if it cannot be used.
    path: Option<String>,
    version: Option<String>,
    /// Why it cannot be used.
    error: Option<AppError>,
}

impl ProgramDto {
    /// From the path of the program and its version, if it matters.
    pub fn new(result: Result<(PathBuf, Option<String>), AppError>) -> Self {
        let home = env::home_dir();
        match result {
            Ok((path, version)) => Self {
                path: Some(short_path(&path.to_string_lossy(), home.as_deref())),
                version,
                error: None,
            },
            Err(error) => Self {
                path: None,
                version: None,
                error: Some(error),
            },
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageDto {
    /// Length of the limit.
    minutes: u32,
    used_percent: f64,
    resets_at: String,
    updated_at: String,
}

impl From<Usage> for UsageDto {
    fn from(Usage { window, updated_at }: Usage) -> Self {
        Self {
            minutes: window.minutes,
            used_percent: window.used_percent,
            resets_at: window.resets_at.to_rfc3339(),
            updated_at: updated_at.to_rfc3339(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AmountDto {
    tokens: i64,
    /// In dollars.
    cost: f64,
}

impl From<Amount> for AmountDto {
    fn from(Amount { tokens, cost }: Amount) -> Self {
        Self { tokens, cost }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenReportDto {
    total: AmountDto,
    mix: TokenMixDto,
    days: Vec<DayUseDto>,
    agents: Vec<AgentUseDto>,
    models: Vec<ModelUseDto>,
    projects: Vec<ProjectUseDto>,
    /// The ones that ever used any, whatever the report is about.
    known_agents: Vec<AgentKind>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TokenMixDto {
    input: AmountDto,
    cache_write: AmountDto,
    cache_read: AmountDto,
    output: AmountDto,
}

#[derive(Debug, Serialize)]
struct DayUseDto {
    /// Such as 2027-01-31.
    day: String,
    #[serde(flatten)]
    amount: AmountDto,
}

#[derive(Debug, Serialize)]
struct AgentUseDto {
    agent: AgentKind,
    conversations: usize,
    #[serde(flatten)]
    amount: AmountDto,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModelUseDto {
    agent: AgentKind,
    model: String,
    has_price: bool,
    #[serde(flatten)]
    amount: AmountDto,
}

#[derive(Debug, Serialize)]
struct ProjectUseDto {
    path: String,
    #[serde(flatten)]
    amount: AmountDto,
}

impl TokenReportDto {
    pub fn new(report: TokenReport, known_agents: Vec<AgentKind>) -> Self {
        let agent = |used: AgentUse| AgentUseDto {
            agent: used.agent,
            conversations: used.conversations,
            amount: used.amount.into(),
        };
        let model = |used: ModelUse| ModelUseDto {
            agent: used.agent,
            model: used.model,
            has_price: used.has_price,
            amount: used.amount.into(),
        };
        Self {
            total: report.total.into(),
            mix: TokenMixDto {
                input: report.mix.input.into(),
                cache_write: report.mix.cache_write.into(),
                cache_read: report.mix.cache_read.into(),
                output: report.mix.output.into(),
            },
            days: report
                .days
                .into_iter()
                .map(|(day, amount)| DayUseDto {
                    day: day.to_string(),
                    amount: amount.into(),
                })
                .collect(),
            agents: report.agents.into_iter().map(agent).collect(),
            models: report.models.into_iter().map(model).collect(),
            projects: report
                .projects
                .into_iter()
                .map(|(path, amount)| ProjectUseDto {
                    path,
                    amount: amount.into(),
                })
                .collect(),
            known_agents,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTotalsDto {
    sessions: u32,
    worked_seconds: i64,
    merged: u32,
    since: Option<String>,
}

impl From<SessionTotals> for SessionTotalsDto {
    fn from(totals: SessionTotals) -> Self {
        Self {
            sessions: totals.sessions,
            worked_seconds: totals.worked_seconds,
            merged: totals.merged,
            since: totals.since.map(|since| since.to_rfc3339()),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundPathDto {
    candidate: String,
    path: String,
    kind: PathKind,
    can_open: bool,
}

impl From<FoundPath> for FoundPathDto {
    fn from(found: FoundPath) -> Self {
        Self {
            candidate: found.candidate,
            path: found.path,
            kind: found.kind,
            can_open: found.can_open,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedPathDto {
    path: String,
    can_open: bool,
    size: Option<u64>,
    content: PathContentDto,
}

impl From<OpenedPath> for OpenedPathDto {
    fn from(opened: OpenedPath) -> Self {
        Self {
            path: opened.path,
            can_open: opened.can_open,
            size: opened.size,
            content: opened.content.into(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
enum PathContentDto {
    Text {
        text: String,
        truncated: bool,
    },
    Image,
    Folder {
        items: Vec<FolderItemDto>,
        truncated: bool,
    },
    Unsupported {
        reason: Unsupported,
    },
}

impl From<PathContent> for PathContentDto {
    fn from(content: PathContent) -> Self {
        match content {
            PathContent::Text { text, truncated } => Self::Text { text, truncated },
            PathContent::Image => Self::Image,
            PathContent::Folder { items, truncated } => Self::Folder {
                items: items.into_iter().map(Into::into).collect(),
                truncated,
            },
            PathContent::Unsupported(reason) => Self::Unsupported { reason },
        }
    }
}

#[derive(Debug, Serialize)]
struct FolderItemDto {
    name: String,
    path: String,
    kind: PathKind,
}

impl From<FolderItem> for FolderItemDto {
    fn from(item: FolderItem) -> Self {
        Self {
            name: item.name,
            path: item.path,
            kind: item.kind,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn describes_an_opened_path_as_the_interface_expects() {
        let value = |size, content| {
            let opened = OpenedPath {
                path: "/a".to_string(),
                can_open: true,
                size,
                content,
            };
            serde_json::to_value(OpenedPathDto::from(opened)).unwrap()
        };
        let item = FolderItem {
            name: "b".to_string(),
            path: "/a/b".to_string(),
            kind: PathKind::File,
        };
        let folder = PathContent::Folder {
            items: vec![item],
            truncated: false,
        };
        assert_eq!(
            value(None, folder),
            json!({
                "path": "/a",
                "canOpen": true,
                "size": null,
                "content": {
                    "type": "folder",
                    "items": [{ "name": "b", "path": "/a/b", "kind": "file" }],
                    "truncated": false,
                },
            })
        );
        assert_eq!(
            value(Some(1), PathContent::Image)["content"],
            json!({ "type": "image" })
        );
        assert_eq!(
            value(Some(1), PathContent::Unsupported(Unsupported::TooLarge))["content"],
            json!({ "type": "unsupported", "reason": "tooLarge" })
        );
    }

    #[test]
    fn shortens_only_paths_in_the_users_folder() {
        let home = Path::new("/Users/me");
        let short = |path| short_path(path, Some(home)).replace('\\', "/");
        assert_eq!(short("/Users/me/Developer/app"), "~/Developer/app");
        assert_eq!(short("/Users/medium/app"), "/Users/medium/app");
        assert_eq!(short_path("/Users/me/app", None), "/Users/me/app");
    }
}
