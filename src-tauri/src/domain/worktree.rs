use serde::Serialize;

use crate::domain::session::Session;

/// A session's own copy of the repository, on its own branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
    /// Branch the session started from, used by the diff and the merge.
    pub base_branch: String,
}

/// A worktree that takes space on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredWorktree {
    pub session: Session,
    /// In bytes.
    pub size: u64,
    /// `None` if it can be deleted without losing work.
    pub kept: Option<KeepReason>,
}

/// Why deleting a worktree would lose something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeepReason {
    SessionOpen,
    Uncommitted,
    /// The branch of the session does not have what is in the folder.
    OtherBranch,
    /// Git could not read it, such as when the repository is gone.
    Unknown,
}
