use std::{
    collections::HashMap,
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use chrono::{DateTime, Utc};

use crate::{
    domain::project::{Project, RecentProject, SuggestedProject},
    error::AppError,
    infra::{claude, git},
    repositories::project_repository::ProjectRepository,
    services::{blocking, session_service::SessionService, worktree_service::WorktreeService},
};

/// As many as fit in the first run screen.
const MAX_SUGGESTIONS: usize = 3;

pub struct ProjectService {
    repository: ProjectRepository,
    worktrees: Arc<WorktreeService>,
}

impl ProjectService {
    pub fn new(repository: ProjectRepository, worktrees: Arc<WorktreeService>) -> Self {
        Self {
            repository,
            worktrees,
        }
    }

    /// Where git is. Fails if it is not installed.
    pub async fn git_program(&self) -> Result<PathBuf, AppError> {
        self.worktrees.git_program().await
    }

    /// The repository that contains `folder`, if sessions can start from it, or
    /// the folder itself, if it is outside git.
    pub async fn find(&self, folder: String) -> Result<Project, AppError> {
        self.worktrees.project(folder).await
    }

    /// Finds the project and remembers that the user opened it. If it was not on
    /// the list, it goes to the top.
    pub async fn open(&self, folder: String) -> Result<Project, AppError> {
        let project = self.find(folder).await?;
        self.repository
            .mark_opened(&project.path, Utc::now())
            .await?;
        Ok(project)
    }

    /// Repositories where the user has run Claude Code, the last one first.
    pub async fn suggestions(&self) -> Result<Vec<SuggestedProject>, AppError> {
        blocking(|| {
            let temporary = [env::temp_dir(), "/tmp".into(), "/private/tmp".into()];
            // On macOS, it is a link to a folder with another name.
            let temporary: Vec<_> = temporary
                .into_iter()
                .flat_map(|dir| [dir.canonicalize().ok(), Some(dir)])
                .flatten()
                .collect();
            Ok(suggest(claude::recent_folders(), &temporary))
        })
        .await
    }

    /// Takes the project off the list. Its folder, branches, worktrees and sessions
    /// stay, so it can be restored. Its open sessions only end with `end_sessions`.
    pub async fn remove(
        &self,
        sessions: &SessionService,
        path: &str,
        end_sessions: bool,
    ) -> Result<(), AppError> {
        if !self.repository.is_listed(path).await? {
            return Err(AppError::ProjectNotFound);
        }
        // Held until the end, so that no session starts in it meanwhile.
        let _closed = sessions.close_project(path, end_sessions).await?;
        if self.repository.remove(path, Utc::now()).await? {
            Ok(())
        } else {
            Err(AppError::ProjectNotFound)
        }
    }

    /// Undoes `remove`: the project goes back to where it was.
    pub async fn restore(&self, path: &str) -> Result<(), AppError> {
        if self.repository.restore(path).await? {
            Ok(())
        } else {
            Err(AppError::ProjectNotFound)
        }
    }

    /// `paths` may be out of date: a project may have come or gone since then.
    pub async fn reorder(&self, paths: &[String]) -> Result<(), AppError> {
        self.repository.reorder(paths).await
    }

    /// In the order of the user.
    pub async fn list(&self) -> Result<Vec<RecentProject>, AppError> {
        let projects = self.repository.list().await?;
        if projects.is_empty() {
            // The first run must work without git, to say that it is missing.
            return Ok(Vec::new());
        }
        let paths: Vec<_> = projects.iter().map(|(path, _)| path.clone()).collect();
        let (plain, repositories): (Vec<_>, Vec<_>) = blocking(move || {
            Ok(paths
                .into_iter()
                .partition(|path| git::is_plain_folder(Path::new(path))))
        })
        .await?;
        // Without repositories, git does not even have to be installed.
        let branches = if repositories.is_empty() {
            Vec::new()
        } else {
            let paths = repositories.clone();
            self.worktrees.current_branches(paths).await?
        };
        let mut branches: HashMap<_, _> = repositories.into_iter().zip(branches).collect();
        Ok(projects
            .into_iter()
            .map(|(path, opened_at)| RecentProject {
                branch: branches.remove(&path).flatten(),
                is_plain: plain.contains(&path),
                path,
                opened_at,
            })
            .collect())
    }
}

/// `folders` has the last used first.
fn suggest(folders: Vec<(PathBuf, DateTime<Utc>)>, temporary: &[PathBuf]) -> Vec<SuggestedProject> {
    let mut projects: Vec<SuggestedProject> = Vec::new();
    for (folder, used_at) in folders {
        if temporary.iter().any(|dir| folder.starts_with(dir)) {
            continue;
        }
        let Some(path) = git::main_repository(&folder).and_then(Path::to_str) else {
            continue;
        };
        // Claude Code may have been used in more than one folder of it.
        if projects.iter().all(|project| project.path != path) {
            let path = path.to_string();
            projects.push(SuggestedProject { path, used_at });
        }
        if projects.len() == MAX_SUGGESTIONS {
            break;
        }
    }
    projects
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn suggests_only_repositories() {
        let code = tempfile::TempDir::new().unwrap();
        let folder = |path: &str| {
            let folder = code.path().join(path);
            fs::create_dir_all(&folder).unwrap();
            folder
        };
        for repository in ["a/.git", "b/.git", "c/.git", "d/.git", "tmp/x/.git"] {
            folder(repository);
        }
        fs::write(
            folder("worktree").join(".git"),
            "gitdir: /a/.git/worktrees/w",
        )
        .unwrap();
        let used = [
            folder("worktree"),
            folder("plain"),
            code.path().join("gone"),
            folder("tmp/x"),
            folder("b/src/inner"),
            folder("a"),
            folder("b"),
            folder("c"),
            folder("d"),
        ];
        let used = used.into_iter().map(|path| (path, Utc::now())).collect();
        let projects = suggest(used, &[code.path().join("tmp")]);
        let paths: Vec<_> = projects
            .iter()
            .map(|project| Path::new(&project.path))
            .collect();
        assert_eq!(paths, ["b", "a", "c"].map(|name| code.path().join(name)));
    }
}
