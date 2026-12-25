use serde::{Deserialize, Serialize};

use crate::domain::{
    agent::AgentKind,
    project::Project,
    session::{Session, SessionId, SessionStatus, TerminalSize},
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
}

impl From<Session> for SessionDto {
    fn from(session: Session) -> Self {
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
