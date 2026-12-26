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

        let broken = TempDir::new().unwrap();
        std::fs::create_dir(broken.path().join(".git")).unwrap();
        let refused = service.open(folder(&broken)).await;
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

#[tokio::test]
async fn opens_a_folder_without_git() {
    let (data, plain) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let repo = repository();
    let (service, _) = open(&data).await;
    let folder = |dir: &TempDir| dir.path().to_str().unwrap().to_string();
    let opened = service.open(folder(&plain)).await.unwrap();
    assert_eq!((opened.path, opened.branch), (folder(&plain), None));
    service.open(folder(&repo)).await.unwrap();

    let list = async || {
        let projects = service.list().await.unwrap();
        let summary = projects
            .into_iter()
            .map(|item| (item.branch, item.is_plain));
        summary.collect::<Vec<_>>()
    };
    let main = (Some("main".to_string()), false);
    assert_eq!(list().await, [main.clone(), (None, true)]);

    // One that is gone is not a folder without git.
    drop(plain);
    assert_eq!(list().await, [main, (None, false)]);
}
