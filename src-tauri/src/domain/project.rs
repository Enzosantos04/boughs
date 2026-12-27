use chrono::{DateTime, Utc};

/// Where sessions start from: a repository or a folder without git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: String,
    /// `None` in a folder without git.
    pub branch: Option<String>,
    /// It has no git, and Boughs starts it with the next session.
    pub can_start_git: bool,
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
    /// A folder without git, which has no branch.
    pub is_plain: bool,
    pub opened_at: DateTime<Utc>,
}
