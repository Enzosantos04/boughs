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

/// How a session that another one started says that its work ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Succeeded,
    Failed,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "Succeeded",
            Self::Failed => "Failed",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Succeeded, Self::Failed]
            .into_iter()
            .find(|outcome| outcome.as_str() == text)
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
    /// `None` if it works right in the folder of the project.
    pub worktree: Option<Worktree>,
    pub status: SessionStatus,
    pub created_at: DateTime<Utc>,
    /// Last status change.
    pub updated_at: DateTime<Utc>,
    /// `None` if it was resumed after the merge.
    pub merged_at: Option<DateTime<Utc>>,
    /// The session that started this one. `None` if it was the user.
    pub parent_id: Option<SessionId>,
    /// What it reported to that session. `None` while it works.
    pub outcome: Option<Outcome>,
    pub report: Option<String>,
    /// Its order in the project, from 0. The repository sets it when it inserts the session.
    pub place: u32,
}

impl Session {
    pub fn new(
        agent: AgentKind,
        prompt: Option<String>,
        repo_path: String,
        worktree: impl Into<Option<Worktree>>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: SessionId::generate(),
            agent,
            claude_session_id: Uuid::new_v4(),
            prompt,
            repo_path,
            worktree: worktree.into(),
            status: SessionStatus::Starting,
            created_at: now,
            updated_at: now,
            merged_at: None,
            parent_id: None,
            outcome: None,
            report: None,
            place: 0,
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
    /// What the agent said at the end of its last turn.
    pub last_message: Option<String>,
    /// What still runs since its last turn.
    pub background: Vec<String>,
    /// The agents that Claude Code runs inside it, oldest first.
    pub subagents: Vec<SubagentOverview>,
    /// Whether its terminal has not been shown yet, because the user did not
    /// start it.
    pub awaiting_terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubagentOverview {
    pub id: String,
    /// The subagent that started it. `None` if it was the session.
    pub parent_id: Option<String>,
    pub name: String,
    pub status: SessionStatus,
    /// Oldest first. The first one is when it started.
    pub changes: Vec<StatusChange>,
    pub activity: Option<Activity>,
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
