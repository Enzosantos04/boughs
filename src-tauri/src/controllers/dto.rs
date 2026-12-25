use serde::{Deserialize, Serialize};

use crate::domain::{
    agent::AgentKind,
    diff::{ChangedFile, Diff, DiffLine, FileDiff, Hunk},
    project::Project,
    session::{Activity, SessionId, SessionOverview, SessionStatus, StatusChange, TerminalSize},
    worktree::Worktree,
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
    branch: String,
}

impl From<Project> for ProjectDto {
    fn from(project: Project) -> Self {
        Self {
            path: project.path,
            branch: project.branch,
        }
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
