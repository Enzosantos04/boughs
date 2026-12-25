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
    cwd: String,
    status: SessionStatus,
}

impl From<Session> for SessionDto {
    fn from(session: Session) -> Self {
        Self {
            id: session.id,
            agent: session.agent.into(),
            cwd: session.cwd.to_string_lossy().into_owned(),
            status: session.status,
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
    /// Tamanho zero quebra o PTY no Windows.
    fn from(size: TerminalSizeDto) -> Self {
        Self {
            cols: size.cols.max(1),
            rows: size.rows.max(1),
        }
    }
}
