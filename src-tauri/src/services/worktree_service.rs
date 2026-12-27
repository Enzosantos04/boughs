use std::path::{Path, PathBuf};

use tokio::sync::{Mutex, OnceCell, Semaphore};
use uuid::Uuid;

use crate::{
    domain::{
        diff::{Diff, FileDiff},
        project::Project,
        worktree::{KeepReason, Worktree},
    },
    error::AppError,
    infra::{
        disk,
        git::{self, Git},
    },
    services::blocking,
};

const SLUG_WORDS: usize = 5;
const SLUG_CHARS: usize = 40;
/// The interface asks for the diff of every session at once.
const PARALLEL_DIFFS: usize = 4;

pub struct WorktreeService {
    /// Outside the user's repository, to keep it clean.
    dir: PathBuf,
    git: OnceCell<Git>,
    /// One at a time, so that two sessions do not choose the same branch name.
    creating: Mutex<()>,
    /// One merge at a time: each one checks the repository before changing it.
    merging: Mutex<()>,
    comparing: Semaphore,
}

impl WorktreeService {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            git: OnceCell::new(),
            creating: Mutex::default(),
            merging: Mutex::default(),
            comparing: Semaphore::new(PARALLEL_DIFFS),
        }
    }

    /// Where the worktrees are.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Where git is. Fails if it is not installed.
    pub async fn git_program(&self) -> Result<PathBuf, AppError> {
        Ok(self.git().await?.program().to_path_buf())
    }

    /// The repository that contains `folder`, if sessions can start from it, or
    /// the folder itself, if it is outside git.
    pub async fn project(&self, folder: String) -> Result<Project, AppError> {
        if is_plain(&folder).await? {
            return Ok(Project {
                path: without_trailing_slash(&folder),
                branch: None,
                can_start_git: blocking(move || Ok(git::can_start_repository(Path::new(&folder))))
                    .await?,
            });
        }
        let git = self.git().await?;
        blocking(move || {
            let (path, branch) = repository(&git, &folder)?;
            Ok(Project {
                path,
                branch: Some(branch),
                can_start_git: false,
            })
        })
        .await
    }

    /// Starts git in a folder without it, so that sessions can have copies and
    /// start others. Returns the path that the project had and the one it has
    /// now, which git may write in another way. `None` if there is nothing to
    /// start, or if it could not: the session works in the folder anyway.
    pub async fn start_git(&self, folder: &str) -> Result<Option<(String, String)>, AppError> {
        if !is_plain(folder).await? {
            return Ok(None);
        }
        let Ok(git) = self.git().await else {
            return Ok(None);
        };
        let folder = without_trailing_slash(folder);
        let _creating = self.creating.lock().await;
        blocking(move || {
            if !git.start_repository(&folder) {
                return Ok(None);
            }
            let path = git.root(&folder)?;
            Ok(Some((folder, path)))
        })
        .await
    }

    /// A repository as if it were a worktree that started from its own branch:
    /// what changed in it is what is not in a commit.
    pub async fn in_place(&self, repo_path: String) -> Result<Worktree, AppError> {
        let git = self.git().await?;
        blocking(move || {
            require_folder(&repo_path)?;
            let branch = git
                .current_branch(&repo_path)?
                .ok_or(AppError::DetachedHead)?;
            Ok(Worktree {
                path: repo_path,
                base_branch: branch.clone(),
                branch,
            })
        })
        .await
    }

    /// Current branch of each repository. `None` if it cannot be read, such as
    /// when the folder is gone.
    pub async fn current_branches(
        &self,
        repos: Vec<String>,
    ) -> Result<Vec<Option<String>>, AppError> {
        let git = self.git().await?;
        blocking(move || {
            let branch = |repo: &String| git.current_branch(repo).ok().flatten();
            Ok(repos.iter().map(branch).collect())
        })
        .await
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
        let _creating = self.creating.lock().await;
        blocking(move || {
            let (repo_path, base_branch) = repository(&git, &folder)?;
            let worktree = add(&git, &dir, &repo_path, &repo_path, base_branch, &slug)?;
            Ok((repo_path, worktree))
        })
        .await
    }

    /// Starts from the last commit of the branch that another worktree of the
    /// repository is on.
    pub async fn create_from(
        &self,
        repo_path: String,
        folder: String,
        prompt: &str,
    ) -> Result<Worktree, AppError> {
        let git = self.git().await?;
        let dir = self.dir.clone();
        let slug = slug(prompt);
        let _creating = self.creating.lock().await;
        blocking(move || {
            require_folder(&folder)?;
            let base_branch = git
                .current_branch(&folder)?
                .ok_or(AppError::SessionDetached)?;
            add(&git, &dir, &repo_path, &folder, base_branch, &slug)
        })
        .await
    }

    /// What the session changed since it left the base branch, committed or not.
    pub async fn diff(&self, worktree: Worktree) -> Result<Diff, AppError> {
        let git = self.git().await?;
        let _permit = self.comparing.acquire().await;
        blocking(move || {
            require_folder(&worktree.path)?;
            let base = git.merge_base(&worktree)?;
            Ok(Diff {
                files: git.changed_files(&worktree.path, &base)?,
                uncommitted: git.has_changes(&worktree.path, true)?,
            })
        })
        .await
    }

    /// `old_path` is the previous name of a renamed file.
    pub async fn file_diff(
        &self,
        worktree: Worktree,
        path: String,
        old_path: Option<String>,
    ) -> Result<FileDiff, AppError> {
        let git = self.git().await?;
        blocking(move || {
            require_folder(&worktree.path)?;
            let base = git.merge_base(&worktree)?;
            let paths: Vec<&str> = old_path.as_deref().into_iter().chain([&*path]).collect();
            git.file_diff(&worktree.path, &base, &paths)
        })
        .await
    }

    /// Commits what is pending in the session and merges it into the base
    /// branch, in the folder that is on it: the user's or, if another session
    /// started this one, the worktree of that session. If it cannot, that
    /// folder stays as it was.
    pub async fn merge(
        &self,
        folder: String,
        worktree: Worktree,
        message: Option<String>,
    ) -> Result<(), AppError> {
        let git = self.git().await?;
        let _merging = self.merging.lock().await;
        blocking(move || merge(&git, &folder, &worktree, message.as_deref())).await
    }

    /// The space each one takes and why it has to stay, if it does. `None` if
    /// its folder is gone.
    pub async fn inspect(
        &self,
        worktrees: Vec<Worktree>,
    ) -> Result<Vec<Option<(u64, Option<KeepReason>)>>, AppError> {
        let git = self.git().await?;
        blocking(move || {
            let inspect = |worktree: &Worktree| {
                let path = Path::new(&worktree.path);
                path.is_dir()
                    .then(|| (disk::folder_size(path), keep_reason(&git, worktree)))
            };
            Ok(worktrees.iter().map(inspect).collect())
        })
        .await
    }

    /// Deletes the folder and keeps the branch, so `restore` can bring it back.
    /// Refuses if something would be lost, except for files that git ignores.
    pub async fn delete(&self, repo_path: String, worktree: Worktree) -> Result<(), AppError> {
        let git = self.git().await?;
        blocking(move || {
            require_folder(&repo_path)?;
            require_folder(&worktree.path)?;
            match keep_reason(&git, &worktree) {
                Some(KeepReason::OtherBranch) => Err(AppError::WorktreeOnOtherBranch),
                Some(KeepReason::Uncommitted) => Err(AppError::WorktreeHasChanges),
                // If git could not read it, it will not delete it either, and says why.
                _ => git.remove_clean_worktree(&repo_path, &worktree),
            }
        })
        .await
    }

    /// Creates the folder again if it was deleted, with what is in the branch.
    pub async fn restore(&self, repo_path: String, worktree: Worktree) -> Result<(), AppError> {
        let git = self.git().await?;
        blocking(move || {
            if Path::new(&worktree.path).is_dir() {
                return Ok(());
            }
            // The repository or the branch may be gone too.
            git.restore_worktree(&repo_path, &worktree)
                .map_err(|_| AppError::FolderMissing(worktree.path))
        })
        .await
    }

    /// Only for a worktree nobody has used yet: whatever is in its folder is
    /// lost. `folder` is on the base branch.
    pub async fn discard(&self, folder: String, worktree: Worktree) -> Result<(), AppError> {
        let git = self.git().await?;
        blocking(move || {
            undo(&git, &folder, &worktree);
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

fn require_folder(path: &str) -> Result<(), AppError> {
    if Path::new(path).is_dir() {
        Ok(())
    } else {
        Err(AppError::FolderMissing(path.to_string()))
    }
}

fn keep_reason(git: &Git, worktree: &Worktree) -> Option<KeepReason> {
    match git.current_branch(&worktree.path) {
        Ok(Some(branch)) if branch == worktree.branch => {}
        Ok(_) => return Some(KeepReason::OtherBranch),
        Err(_) => return Some(KeepReason::Unknown),
    }
    match git.has_changes(&worktree.path, true) {
        Ok(false) => None,
        Ok(true) => Some(KeepReason::Uncommitted),
        Err(_) => Some(KeepReason::Unknown),
    }
}

fn merge(
    git: &Git,
    repo_path: &str,
    worktree: &Worktree,
    message: Option<&str>,
) -> Result<(), AppError> {
    let base = &worktree.base_branch;
    require_folder(repo_path)?;
    require_folder(&worktree.path)?;

    // Everything that can be checked comes before the first change.
    let current = git
        .current_branch(repo_path)?
        .ok_or(AppError::DetachedHead)?;
    if current != *base {
        return Err(AppError::WrongBranch {
            current,
            base: base.clone(),
        });
    }
    if git.is_merging(repo_path)? {
        return Err(AppError::MergeInProgress);
    }
    // New files do not count: git refuses the merge if it would overwrite one.
    if git.has_changes(repo_path, false)? {
        return Err(AppError::UncommittedChanges);
    }
    // The agent may have renamed the branch or switched to another.
    let branch = git
        .current_branch(&worktree.path)?
        .ok_or(AppError::SessionDetached)?;
    let conflicts = git.conflicts(&worktree.path)?;
    if !conflicts.is_empty() {
        return Err(AppError::SessionConflict(conflicts));
    }

    if git.has_changes(&worktree.path, true)? {
        let message = message.ok_or(AppError::CommitMessageMissing)?;
        git.commit_all(&worktree.path, message)?;
    }
    if !git.is_ahead(repo_path, &branch, base)? {
        return Err(AppError::NothingToMerge);
    }
    let Err(error) = git.merge(repo_path, &branch) else {
        return Ok(());
    };
    // Without a merge in progress, git refused before changing anything.
    if !git.is_merging(repo_path)? {
        return Err(error);
    }
    let files = git.conflicts(repo_path);
    git.abort_merge(repo_path)?;
    match files? {
        files if files.is_empty() => Err(error),
        files => Err(AppError::MergeConflict {
            base: base.clone(),
            files,
        }),
    }
}

/// Creates the branch and the folder. `folder` is on the base branch.
fn add(
    git: &Git,
    dir: &Path,
    repo_path: &str,
    folder: &str,
    base_branch: String,
    slug: &str,
) -> Result<Worktree, AppError> {
    let worktree = plan(dir, repo_path, base_branch, slug, &git.branches(folder)?)?;
    if let Err(error) = git.add_worktree(folder, &worktree) {
        // A failing post-checkout hook reports an error with the worktree already created.
        if Path::new(&worktree.path).exists() {
            undo(git, folder, &worktree);
        }
        return Err(error);
    }
    Ok(worktree)
}

/// Best effort: what is left behind does not get in the way of other sessions.
/// Git only deletes the branch from a folder that has its commits.
fn undo(git: &Git, folder: &str, worktree: &Worktree) {
    let _ = git.remove_worktree(folder, worktree);
    let _ = git.delete_merged_branch(folder, &worktree.branch);
}

/// Whether the folder is outside git.
pub async fn is_plain(folder: &str) -> Result<bool, AppError> {
    let folder = PathBuf::from(folder);
    blocking(move || Ok(git::is_plain_folder(&folder))).await
}

/// So that the same folder is always the same project.
fn without_trailing_slash(folder: &str) -> String {
    let path: PathBuf = Path::new(folder).components().collect();
    path.to_string_lossy().into_owned()
}

/// The root and the current branch of the repository that contains `folder`.
fn repository(git: &Git, folder: &str) -> Result<(String, String), AppError> {
    let path = git.root(folder)?;
    let branch = git.current_branch(&path)?.ok_or(AppError::DetachedHead)?;
    if !git.has_commits(&path)? {
        return Err(AppError::EmptyRepository);
    }
    Ok((path, branch))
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

/// The slug as it is, or with a number if there is a branch with that name.
fn available(slug: &str, branches: &[String]) -> String {
    let is_taken = |name: &str| {
        branches.iter().any(|branch| {
            // Some file systems do not tell `Fix` from `fix`.
            let branch = branch.to_lowercase();
            // Git does not allow `fix` next to `fix/login`.
            branch
                .strip_prefix(name)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    };
    let mut name = slug.to_string();
    let mut number = 2;
    while is_taken(&name) {
        name = format!("{slug}-{number}");
        number += 1;
    }
    name
}

fn plan(
    dir: &Path,
    repo_path: &str,
    base_branch: String,
    slug: &str,
    branches: &[String],
) -> Result<Worktree, AppError> {
    let mut code = Uuid::new_v4().simple().to_string();
    code.truncate(8);
    let folder = match Path::new(repo_path)
        .file_name()
        .and_then(|repo| repo.to_str())
    {
        Some(repo) => format!("{repo}-{code}"),
        None => code.clone(),
    };
    let path = dir
        .join(folder)
        .into_os_string()
        .into_string()
        .map_err(|path| AppError::Internal(format!("path is not valid UTF-8: {path:?}")))?;
    Ok(Worktree {
        path,
        branch: if slug.is_empty() {
            format!("session-{code}")
        } else {
            available(slug, branches)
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

    #[test]
    fn numbers_a_branch_name_that_is_taken() {
        let name = |branches: &[&str]| {
            let branches: Vec<String> = branches.iter().map(|name| name.to_string()).collect();
            available("fix", &branches)
        };
        assert_eq!(name(&["main", "fix-the-bug", "team/fix"]), "fix");
        assert_eq!(name(&["fix"]), "fix-2");
        assert_eq!(name(&["Fix", "fix-2"]), "fix-3");
        assert_eq!(name(&["fix/login"]), "fix-2");
    }
}
