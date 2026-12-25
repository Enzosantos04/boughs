use std::sync::Arc;

use chrono::Utc;

use crate::{
    domain::project::{Project, RecentProject},
    error::AppError,
    repositories::project_repository::ProjectRepository,
    services::worktree_service::WorktreeService,
};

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

    /// Fails if git is not installed.
    pub async fn check_git(&self) -> Result<(), AppError> {
        self.worktrees.check_git().await
    }

    /// The repository that contains `folder`, if sessions can start from it.
    pub async fn find(&self, folder: String) -> Result<Project, AppError> {
        self.worktrees.project(folder).await
    }

    /// Finds the project and remembers that the user opened it.
    pub async fn open(&self, folder: String) -> Result<Project, AppError> {
        let project = self.find(folder).await?;
        self.repository
            .mark_opened(&project.path, Utc::now())
            .await?;
        Ok(project)
    }

    /// Most recently opened first.
    pub async fn list(&self) -> Result<Vec<RecentProject>, AppError> {
        let projects = self.repository.list().await?;
        if projects.is_empty() {
            // The first run must work without git, to say that it is missing.
            return Ok(Vec::new());
        }
        let paths = projects.iter().map(|(path, _)| path.clone()).collect();
        let branches = self.worktrees.current_branches(paths).await?;
        Ok(projects
            .into_iter()
            .zip(branches)
            .map(|((path, opened_at), branch)| RecentProject {
                path,
                branch,
                opened_at,
            })
            .collect())
    }
}
