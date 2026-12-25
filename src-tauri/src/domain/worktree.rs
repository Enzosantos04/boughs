/// A session's own copy of the repository, on its own branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
    /// Branch the session started from, used by the diff and the merge.
    pub base_branch: String,
}
