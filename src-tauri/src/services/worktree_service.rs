use std::path::{Path, PathBuf};

use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::{
    domain::{project::Project, worktree::Worktree},
    error::AppError,
    infra::git::Git,
    services::blocking,
};

const BRANCH_PREFIX: &str = "boughs/";
const SLUG_WORDS: usize = 5;
const SLUG_CHARS: usize = 40;

pub struct WorktreeService {
    /// Outside the user's repository, to keep it clean.
    dir: PathBuf,
    git: OnceCell<Git>,
}

impl WorktreeService {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            git: OnceCell::new(),
        }
    }

    /// The repository that contains `folder`, if sessions can start from it.
    pub async fn project(&self, folder: String) -> Result<Project, AppError> {
        let git = self.git().await?;
        blocking(move || project(&git, &folder)).await
    }

    /// Starts from the last commit of the current branch: uncommitted changes
    /// stay behind. Returns the repository root too, as `folder` may be inside it.
    pub async fn create(
        &self,
        folder: String,
        prompt: Option<&str>,
    ) -> Result<(String, Worktree), AppError> {
        let git = self.git().await?;
        let dir = self.dir.clone();
        let slug = prompt.map(slug).unwrap_or_default();
        blocking(move || {
            let Project {
                path: repo_path,
                branch: base_branch,
            } = project(&git, &folder)?;
            let worktree = plan(&dir, &repo_path, base_branch, &slug)?;
            if let Err(error) = git.add_worktree(&repo_path, &worktree) {
                // A failing post-checkout hook reports an error with the worktree already created.
                if Path::new(&worktree.path).exists() {
                    undo(&git, &repo_path, &worktree);
                }
                return Err(error);
            }
            Ok((repo_path, worktree))
        })
        .await
    }

    /// Only for a worktree nobody has used yet: whatever is in the folder is lost.
    pub async fn discard(&self, repo_path: String, worktree: Worktree) -> Result<(), AppError> {
        let git = self.git().await?;
        blocking(move || {
            undo(&git, &repo_path, &worktree);
            Ok(())
        })
        .await
    }

    async fn git(&self) -> Result<Git, AppError> {
        // Only success is cached: after an error, the user can install it and try again.
        self.git
            .get_or_try_init(|| blocking(Git::find))
            .await
            .cloned()
    }
}

/// Best effort: what is left behind does not get in the way of other sessions.
fn undo(git: &Git, repo_path: &str, worktree: &Worktree) {
    let _ = git.remove_worktree(repo_path, worktree);
    let _ = git.delete_merged_branch(repo_path, &worktree.branch);
}

fn project(git: &Git, folder: &str) -> Result<Project, AppError> {
    let path = git.root(folder)?;
    let branch = git.current_branch(&path)?.ok_or(AppError::DetachedHead)?;
    if !git.has_commits(&path)? {
        return Err(AppError::EmptyRepository);
    }
    Ok(Project { path, branch })
}

/// The first words of the prompt, in a form that is always valid in a branch name.
fn slug(prompt: &str) -> String {
    let words: Vec<String> = prompt
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .take(SLUG_WORDS)
        .map(str::to_lowercase)
        .collect();
    let slug: String = words.join("-").chars().take(SLUG_CHARS).collect();
    slug.trim_end_matches('-').to_string()
}

fn plan(
    dir: &Path,
    repo_path: &str,
    base_branch: String,
    slug: &str,
) -> Result<Worktree, AppError> {
    let mut name = Uuid::new_v4().simple().to_string();
    name.truncate(8);
    let folder = match Path::new(repo_path)
        .file_name()
        .and_then(|repo| repo.to_str())
    {
        Some(repo) => format!("{repo}-{name}"),
        None => name.clone(),
    };
    let path = dir
        .join(folder)
        .into_os_string()
        .into_string()
        .map_err(|path| AppError::Internal(format!("path is not valid UTF-8: {path:?}")))?;
    Ok(Worktree {
        path,
        branch: if slug.is_empty() {
            format!("{BRANCH_PREFIX}{name}")
        } else {
            format!("{BRANCH_PREFIX}{slug}-{name}")
        },
        base_branch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_branch_name_from_the_prompt() {
        assert_eq!(
            slug("Show the delivery estimate on the product page."),
            "show-the-delivery-estimate-on"
        );
        assert_eq!(
            slug("  Correção: não quebrar\n~^:?*[\\.lock"),
            "correção-não-quebrar-lock"
        );
        assert_eq!(slug("..."), "");
        assert_eq!(slug(&"a".repeat(100)).len(), SLUG_CHARS);
    }
}
