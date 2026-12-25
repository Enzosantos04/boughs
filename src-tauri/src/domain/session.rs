use std::{fmt, str::FromStr};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{agent::AgentKind, worktree::Worktree};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SessionId(Uuid);

impl SessionId {
    pub fn generate() -> Self {
        Self(Uuid::new_v4())
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for SessionId {
    type Err = uuid::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.parse().map(Self)
    }
}

/// The other statuses in the architecture document come with the hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SessionStatus {
    Starting,
    Stopped,
}

impl SessionStatus {
    const ALL: [Self; 2] = [Self::Starting, Self::Stopped];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "Starting",
            Self::Stopped => "Stopped",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub id: SessionId,
    pub agent: AgentKind,
    /// Claude Code conversation ID, used to resume.
    pub claude_session_id: Uuid,
    /// First message to the agent, also used to name the session.
    pub prompt: Option<String>,
    pub repo_path: String,
    /// `None` in sessions created before worktrees existed.
    pub worktree: Option<Worktree>,
    pub status: SessionStatus,
    pub created_at: DateTime<Utc>,
    /// Last status change.
    pub updated_at: DateTime<Utc>,
}

impl Session {
    pub fn new(
        agent: AgentKind,
        prompt: Option<String>,
        repo_path: String,
        worktree: Worktree,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: SessionId::generate(),
            agent,
            claude_session_id: Uuid::new_v4(),
            prompt,
            repo_path,
            worktree: Some(worktree),
            status: SessionStatus::Starting,
            created_at: now,
            updated_at: now,
        }
    }

    pub fn ended_at(&self) -> Option<DateTime<Utc>> {
        (self.status == SessionStatus::Stopped).then_some(self.updated_at)
    }

    /// Folder the agent runs in.
    pub fn working_dir(&self) -> &str {
        self.worktree
            .as_ref()
            .map_or(&self.repo_path, |worktree| &worktree.path)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}
