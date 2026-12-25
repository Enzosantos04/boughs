mod common;

use std::sync::Arc;

use boughs_lib::{
    error::AppError,
    infra::database,
    repositories::project_repository::ProjectRepository,
    services::{project_service::ProjectService, worktree_service::WorktreeService},
};
use common::{git, repository};
use sqlx::SqlitePool;
use tempfile::TempDir;

async fn open(data: &TempDir) -> (ProjectService, SqlitePool) {
    let pool = database::open(&data.path().join("boughs.db"))
        .await
        .unwrap();
    let worktrees = Arc::new(WorktreeService::new(data.path().join("worktrees")));
    let repository = ProjectRepository::new(pool.clone());
    (ProjectService::new(repository, worktrees), pool)
}

#[tokio::test]
async fn remembers_the_projects_the_user_opened() {
    let data = TempDir::new().unwrap();
    let (first, second) = (repository(), repository());
    let folder = |repo: &TempDir| repo.path().to_str().unwrap().to_string();
    {
        let (service, _) = open(&data).await;
        assert_eq!(service.list().await.unwrap(), []);
        service.open(folder(&first)).await.unwrap();
        service.open(folder(&second)).await.unwrap();
        // Only looking at it does not count.
        service.find(folder(&first)).await.unwrap();

        let plain = TempDir::new().unwrap();
        let refused = service.open(folder(&plain)).await;
        assert!(matches!(refused, Err(AppError::NotARepository(_))));
    }

    let (service, _) = open(&data).await;
    git(first.path(), &["switch", "--quiet", "-c", "other"]);
    let first_path = service.find(folder(&first)).await.unwrap().path;
    let second_path = service.find(folder(&second)).await.unwrap().path;
    let list = async || {
        let projects = service.list().await.unwrap();
        let summary = projects.into_iter().map(|item| (item.path, item.branch));
        summary.collect::<Vec<_>>()
    };
    let other = (first_path, Some("other".to_string()));
    assert_eq!(
        list().await,
        [
            (second_path.clone(), Some("main".to_string())),
            other.clone()
        ]
    );

    // Opening again puts it first, without repeating it. A folder that is gone stays.
    service.open(folder(&first)).await.unwrap();
    drop(second);
    assert_eq!(list().await, [other, (second_path, None)]);
}
