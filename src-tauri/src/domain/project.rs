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

/// The path of every project after the user chose an order. `projects` says
/// which ones are on the list. The ones that the user did not see stay in place:
/// the removed ones and those that came to the list meanwhile.
pub fn reorder(projects: &[(String, bool)], chosen: &[String]) -> Vec<String> {
    let mut moved: Vec<&String> = Vec::new();
    for path in chosen {
        let is_listed = projects
            .iter()
            .any(|(known, listed)| *listed && known == path);
        if is_listed && !moved.contains(&path) {
            moved.push(path);
        }
    }
    let mut next = moved.clone().into_iter();
    projects
        .iter()
        .map(|(path, _)| {
            let place = moved.contains(&path).then(|| next.next()).flatten();
            place.unwrap_or(path).clone()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_list_does_not_move_what_it_does_not_have() {
        let paths = |text: &str| -> Vec<String> { text.chars().map(String::from).collect() };
        // `r` was removed, and `n` came after the user saw the list.
        let projects: Vec<_> = paths("narbc")
            .into_iter()
            .map(|path| (path.clone(), path != "r"))
            .collect();
        for (chosen, expected) in [
            ("cab", "ncrab"),
            ("bac", "nbrac"),
            ("crab", "ncrab"),
            ("cxab", "ncrab"),
            ("ccab", "ncrab"),
            ("ca", "ncrba"),
            ("", "narbc"),
        ] {
            assert_eq!(reorder(&projects, &paths(chosen)), paths(expected));
        }
    }
}
