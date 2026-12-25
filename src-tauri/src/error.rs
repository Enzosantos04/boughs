use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Invalid folder: {0}")]
    InvalidDirectory(String),
    #[error("{0} is not available yet")]
    AgentUnavailable(&'static str),
    #[error("Session not found")]
    SessionNotFound,
    #[error("The session has already ended")]
    SessionClosed,
    #[error("End the session before removing it")]
    SessionRunning,
    #[error("The session is already open")]
    SessionOpen,
    #[error("The folder of this session no longer exists: {0}")]
    FolderMissing(String),
    #[error("Could not find `{0}`. Install it and try again.")]
    ExecutableNotFound(&'static str),
    #[error(
        "Claude Code {found} is installed, but Boughs needs {minimum} or newer. Run `claude update`."
    )]
    ClaudeOutdated { found: String, minimum: String },
    #[error("Could not read the Claude Code version: {0}")]
    ClaudeVersion(String),
    #[error("The folder must be a git repository. Git said: {0}")]
    NotARepository(String),
    #[error("This repository has no commits yet. Make the first one and try again.")]
    EmptyRepository,
    #[error("This repository is not on a branch. Switch to one and try again.")]
    DetachedHead,
    #[error("Git failed: {0}")]
    Git(String),
    #[error("Terminal failed: {0}")]
    Pty(String),
    #[error("Database failed: {0}")]
    Database(String),
    #[error("Internal error: {0}")]
    Internal(String),
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.to_string())
    }
}

/// React only gets the message, ready to display.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
