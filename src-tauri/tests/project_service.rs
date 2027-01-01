mod common;

use std::sync::Arc;

use boughs_lib::{
    domain::{agent::AgentKind, session::Session},
    error::AppError,
    infra::database,
    repositories::{
        project_repository::ProjectRepository, session_repository::SessionRepository,
        settings_repository::SettingsRepository, usage_repository::UsageRepository,
    },
    services::{
        notification_service::NotificationService, project_service::ProjectService,
        session_service::SessionService, settings_service::SettingsService,
        usage_service::UsageService, worktree_service::WorktreeService,
    },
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

    // Opening again does not move it. A folder that is gone stays.
    service.open(folder(&first)).await.unwrap();
    drop(second);
    assert_eq!(list().await, [(second_path, None), other]);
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

async fn sessions(data: &TempDir, pool: &SqlitePool) -> SessionService {
    let settings = SettingsService::load(SettingsRepository::new(pool.clone()));
    let settings = Arc::new(settings.await.unwrap());
    let notifications = Arc::new(NotificationService::new(settings.clone()).0);
    let usage = UsageService::new(UsageRepository::new(pool.clone()), notifications.clone());
    let worktrees = WorktreeService::new(data.path().join("worktrees"));
    let repository = SessionRepository::new(pool.clone());
    let started = SessionService::start(
        repository,
        worktrees.into(),
        Arc::default(),
        settings,
        usage.into(),
        notifications,
    );
    started.await.unwrap().0
}

async fn paths(service: &ProjectService) -> Vec<String> {
    let projects = service.list().await.unwrap();
    projects.into_iter().map(|project| project.path).collect()
}

/// Opens folders without git, so that the last one is at the top.
async fn open_folders<const N: usize>(service: &ProjectService) -> ([TempDir; N], [String; N]) {
    let folders = std::array::from_fn(|_| TempDir::new().unwrap());
    let paths = std::array::from_fn(|index| {
        let folder: &TempDir = &folders[index];
        folder.path().to_str().unwrap().to_string()
    });
    for path in &paths {
        service.open(path.clone()).await.unwrap();
    }
    (folders, paths)
}

#[tokio::test]
async fn keeps_the_order_from_before_the_user_could_choose_it() {
    let data = TempDir::new().unwrap();
    let (_, pool) = open(&data).await;
    // As it was before the migration, with something in it.
    for change in [
        "ALTER TABLE projects DROP COLUMN position",
        "ALTER TABLE projects DROP COLUMN removed_at",
        "DELETE FROM _sqlx_migrations WHERE version = 12",
        "INSERT INTO projects VALUES
            ('/old', '2026-01-01T00:00:00+00:00'), ('/new', '2026-03-01T00:00:00+00:00'),
            ('/tie-b', '2026-02-01T00:00:00+00:00'), ('/tie-a', '2026-02-01T00:00:00+00:00')",
    ] {
        sqlx::query(change).execute(&pool).await.unwrap();
    }
    pool.close().await;

    let (service, pool) = open(&data).await;
    assert_eq!(paths(&service).await, ["/new", "/tie-a", "/tie-b", "/old"]);
    let positions: Vec<i64> = sqlx::query_scalar("SELECT position FROM projects ORDER BY position")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(positions, [0, 1, 2, 3]);
}

#[tokio::test]
async fn the_order_only_changes_when_the_user_moves_something() {
    let data = TempDir::new().unwrap();
    let (service, _) = open(&data).await;
    let (_folders, [a, b, c]) = open_folders(&service).await;
    let order = |paths: &[&String]| -> Vec<String> { paths.iter().copied().cloned().collect() };
    assert_eq!(paths(&service).await, order(&[&c, &b, &a]));

    service.reorder(&order(&[&a, &c, &b])).await.unwrap();
    service.open(b.clone()).await.unwrap();
    assert_eq!(paths(&service).await, order(&[&a, &c, &b]));

    // From a list without the new one, and with one that never existed.
    let (_folder, [new]) = open_folders(&service).await;
    let unknown = "/unknown".to_string();
    let old = order(&[&b, &unknown, &a, &c]);
    service.reorder(&old).await.unwrap();
    assert_eq!(paths(&service).await, order(&[&new, &b, &a, &c]));

    let (service, _) = open(&data).await;
    assert_eq!(paths(&service).await, order(&[&new, &b, &a, &c]));
}

#[tokio::test]
async fn a_removed_project_goes_back_to_its_place_or_to_the_top() {
    let data = TempDir::new().unwrap();
    let (service, pool) = open(&data).await;
    let sessions = sessions(&data, &pool).await;
    let (folders, [a, b, c]) = open_folders(&service).await;
    let order = |paths: &[&String]| -> Vec<String> { paths.iter().copied().cloned().collect() };
    let session = Session::new(AgentKind::Claude, None, b.clone(), None);
    let repository = SessionRepository::new(pool.clone());
    repository.insert(&session).await.unwrap();

    service.remove(&sessions, &b, false).await.unwrap();
    assert_eq!(paths(&service).await, order(&[&c, &a]));
    let again = service.remove(&sessions, &b, false).await;
    assert!(matches!(again, Err(AppError::ProjectNotFound)));
    assert!(folders[1].path().is_dir());
    assert_eq!(sessions.list().await.unwrap().len(), 1);

    // Even if the others moved, and with a list that still has it.
    service.reorder(&order(&[&a, &b, &c])).await.unwrap();
    assert_eq!(paths(&service).await, order(&[&a, &c]));
    service.restore(&b).await.unwrap();
    assert_eq!(paths(&service).await, order(&[&a, &b, &c]));
    let again = service.restore(&b).await;
    assert!(matches!(again, Err(AppError::ProjectNotFound)));

    // Looking at it does not bring it back, and neither does reopening the app.
    service.remove(&sessions, &b, false).await.unwrap();
    service.find(b.clone()).await.unwrap();
    let (service, _) = open(&data).await;
    assert_eq!(paths(&service).await, order(&[&a, &c]));

    // Opening the folder does.
    service.open(b.clone()).await.unwrap();
    assert_eq!(paths(&service).await, order(&[&b, &a, &c]));
    assert_eq!(sessions.list().await.unwrap()[0].session.id, session.id);
}
