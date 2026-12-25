/// The user's repository, where sessions start from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub path: String,
    pub branch: String,
}
