use std::{fmt, str::FromStr};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::{agent::AgentKind, settings::Language, worktree::Worktree};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SessionStatus {
    /// No word from Claude Code yet.
    Starting,
    Working,
    NeedsYou,
    /// The turn is over. The session is still open and takes another prompt.
    Done,
    /// The turn ended with an API error.
    Failed,
    /// The process is gone.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusChange {
    pub status: SessionStatus,
    pub at: DateTime<Utc>,
}

impl StatusChange {
    pub fn now(status: SessionStatus) -> Self {
        Self {
            status,
            at: Utc::now(),
        }
    }
}

impl SessionStatus {
    /// Whether the agent may still be changing files.
    pub fn is_busy(self) -> bool {
        matches!(self, Self::Starting | Self::Working | Self::NeedsYou)
    }

    const ALL: [Self; 6] = [
        Self::Starting,
        Self::Working,
        Self::NeedsYou,
        Self::Done,
        Self::Failed,
        Self::Stopped,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "Starting",
            Self::Working => "Working",
            Self::NeedsYou => "NeedsYou",
            Self::Done => "Done",
            Self::Failed => "Failed",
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
    /// `None` if it was resumed after the merge.
    pub merged_at: Option<DateTime<Utc>>,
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
            merged_at: None,
        }
    }

    pub fn ended_at(&self) -> Option<DateTime<Utc>> {
        (self.status == SessionStatus::Stopped).then_some(self.updated_at)
    }

    /// The first line of the prompt or, without one, the branch.
    pub fn title(&self, language: Language) -> String {
        let prompt = self.prompt.as_deref().and_then(|text| text.lines().next());
        let branch = || self.worktree.as_ref().map(|worktree| &*worktree.branch);
        let untitled = match language {
            Language::English => "Untitled session",
            Language::Portuguese => "Sessão sem nome",
        };
        prompt.or_else(branch).unwrap_or(untitled).to_string()
    }

    /// Folder the agent runs in.
    pub fn working_dir(&self) -> &str {
        self.worktree
            .as_ref()
            .map_or(&self.repo_path, |worktree| &worktree.path)
    }
}

/// A session with what the interface shows about its progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionOverview {
    pub session: Session,
    /// Oldest first.
    pub changes: Vec<StatusChange>,
    /// What it waits for or, if it is working, the last tool it used.
    pub activity: Option<Activity>,
    /// Error code of the last turn, if it failed.
    pub failure: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub tool: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}
