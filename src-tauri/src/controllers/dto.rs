use serde::{Deserialize, Serialize};

use crate::domain::{
    agent::AgentKind,
    session::{Session, SessionId, SessionStatus, TerminalSize},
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
pub struct SessionDto {
    id: SessionId,
    agent: AgentDto,
    repo_path: String,
    status: SessionStatus,
    created_at: String,
}

impl From<Session> for SessionDto {
    fn from(session: Session) -> Self {
        Self {
            id: session.id,
            agent: session.agent.into(),
            repo_path: session.repo_path,
            status: session.status,
            created_at: session.created_at.to_rfc3339(),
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
