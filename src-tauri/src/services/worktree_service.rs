use std::path::{Path, PathBuf};

use tokio::sync::OnceCell;
use uuid::Uuid;

use crate::{domain::worktree::Worktree, error::AppError, infra::git::Git, services::blocking};

const BRANCH_PREFIX: &str = "boughs/";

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

    /// Starts from the last commit of the current branch: uncommitted changes
    /// stay behind. Returns the repository root too, as `folder` may be inside it.
    pub async fn create(&self, folder: String) -> Result<(String, Worktree), AppError> {
        let git = self.git().await?;
        let dir = self.dir.clone();
        blocking(move || {
            let repo_path = git.root(&folder)?;
            let base_branch = git
                .current_branch(&repo_path)?
                .ok_or(AppError::DetachedHead)?;
            if !git.has_commits(&repo_path)? {
                return Err(AppError::EmptyRepository);
            }
            let worktree = plan(&dir, &repo_path, base_branch)?;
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

fn plan(dir: &Path, repo_path: &str, base_branch: String) -> Result<Worktree, AppError> {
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
        branch: format!("{BRANCH_PREFIX}{name}"),
        base_branch,
    })
}
