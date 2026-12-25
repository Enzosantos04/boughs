use chrono::{DateTime, Utc};

/// The user's repository, where sessions start from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: String,
    pub branch: String,
}

/// A repository where the user has run Claude Code, outside Boughs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestedProject {
    pub path: String,
    pub used_at: DateTime<Utc>,
}

/// A project the user has opened before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentProject {
    pub path: String,
    /// `None` if the folder is gone or is not on a branch.
    pub branch: Option<String>,
    pub opened_at: DateTime<Utc>,
}
