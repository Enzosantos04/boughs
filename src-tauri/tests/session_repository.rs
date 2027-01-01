use std::sync::Arc;

use boughs_lib::{
    domain::{
        agent::AgentKind,
        session::{Outcome, Session, SessionId, SessionStatus, StatusChange, TerminalSize},
        worktree::Worktree,
    },
    error::AppError,
    infra::database,
    repositories::{
        project_repository::ProjectRepository, session_repository::SessionRepository,
        settings_repository::SettingsRepository, task_repository::TaskRepository,
        usage_repository::UsageRepository,
    },
    services::{
        notification_service::NotificationService, session_service::SessionService,
        settings_service::SettingsService, usage_service::UsageService,
        worktree_service::WorktreeService,
    },
};
use chrono::Utc;
use tempfile::TempDir;
use uuid::Uuid;

async fn open(dir: &TempDir) -> SessionRepository {
    let path = dir.path().join("data").join("boughs.db");
    SessionRepository::new(database::open(&path).await.unwrap())
}

async fn start(dir: &TempDir, repository: &SessionRepository) -> SessionService {
    let pool = database::open(&dir.path().join("data").join("boughs.db"))
        .await
        .unwrap();
    let settings = SettingsService::load(SettingsRepository::new(pool.clone()))
        .await
        .unwrap();
    let settings = Arc::new(settings);
    let notifications = Arc::new(NotificationService::new(settings.clone()).0);
    let usage = UsageService::new(UsageRepository::new(pool), notifications.clone()).into();
    let worktrees = WorktreeService::new(dir.path().join("worktrees")).into();
    SessionService::start(
        repository.clone(),
        worktrees,
        Arc::default(),
        settings,
        usage,
        notifications,
    )
    .await
    .unwrap()
    .0
}

fn session(path: &str) -> Session {
    let worktree = Worktree {
        path: format!("/worktrees{path}"),
        branch: "boughs/1".into(),
        base_branch: "main".into(),
    };
    Session::new(
        AgentKind::Claude,
        Some("Fix it".into()),
        path.into(),
        worktree,
    )
}

async fn history(repository: &SessionRepository, id: SessionId) -> Vec<SessionStatus> {
    let changes = repository.status_changes().await.unwrap();
    changes
        .get(&id)
        .into_iter()
        .flatten()
        .map(|change| change.status)
        .collect()
}

#[tokio::test]
async fn keeps_sessions_after_reopening() {
    let dir = TempDir::new().unwrap();
    let first = session("/projects/café");
    let second = Session {
        parent_id: Some(first.id),
        ..session("/projects/b")
    };
    {
        let repository = open(&dir).await;
        repository.insert(&first).await.unwrap();
        repository.insert(&second).await.unwrap();
    }
    let sessions = open(&dir).await.list().await.unwrap();
    assert_eq!(sessions, [second, first]);
}

#[tokio::test]
async fn reads_sessions_from_before_worktrees() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let mut old = session("/a");
    old.worktree = None;
    let mut other = session("/b");
    other.worktree = None;
    repository.insert(&old).await.unwrap();
    repository.insert(&other).await.unwrap();
    assert_eq!(repository.list().await.unwrap(), [other, old.clone()]);
    assert_eq!(old.working_dir(), "/a");
}

#[tokio::test]
async fn updates_and_deletes_only_the_given_session() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let (first, second) = (session("/a"), session("/b"));
    repository.insert(&first).await.unwrap();
    repository.insert(&second).await.unwrap();

    repository
        .change_status(first.id, StatusChange::now(SessionStatus::Stopped))
        .await
        .unwrap();
    let sessions = repository.list().await.unwrap();
    assert_eq!(sessions[0].status, SessionStatus::Starting);
    assert_eq!(sessions[0].ended_at(), None);
    assert_eq!(sessions[1].status, SessionStatus::Stopped);
    assert!(sessions[1].ended_at().unwrap() > first.created_at);

    assert!(repository.delete(first.id).await.unwrap());
    assert!(!repository.delete(first.id).await.unwrap());
    assert_eq!(repository.list().await.unwrap()[0].id, second.id);
    assert_eq!(repository.list().await.unwrap().len(), 1);
    assert_eq!(history(&repository, first.id).await, []);
    assert_eq!(
        history(&repository, second.id).await,
        [SessionStatus::Starting]
    );
}

#[tokio::test]
async fn records_the_history_until_the_session_stops() {
    use SessionStatus::*;
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let (first, second) = (session("/a"), session("/b"));
    repository.insert(&first).await.unwrap();
    repository.insert(&second).await.unwrap();

    let last = StatusChange::now(NeedsYou);
    for change in [StatusChange::now(Working), last] {
        repository.change_status(first.id, change).await.unwrap();
    }
    let changes = repository.status_changes().await.unwrap();
    assert_eq!(changes[&first.id].last(), Some(&last));

    repository.stop_all().await.unwrap();
    let late = StatusChange::now(Working);
    repository.change_status(first.id, late).await.unwrap();
    repository.stop_all().await.unwrap();
    assert_eq!(
        history(&repository, first.id).await,
        [Starting, Working, NeedsYou, Stopped]
    );
    assert_eq!(history(&repository, second.id).await, [Starting, Stopped]);
    assert_eq!(repository.list().await.unwrap()[1].status, Stopped);
}

#[tokio::test]
async fn moves_the_sessions_and_the_project_together() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let pool = database::open(&dir.path().join("data").join("boughs.db"))
        .await
        .unwrap();
    let projects = ProjectRepository::new(pool);
    for path in ["/a", "/b"] {
        repository.insert(&session(path)).await.unwrap();
        projects.mark_opened(path, Utc::now()).await.unwrap();
    }
    repository.move_project("/a", "/c").await.unwrap();
    let sessions = repository.list().await.unwrap();
    let mut paths: Vec<_> = sessions.iter().map(|session| &session.repo_path).collect();
    paths.sort();
    assert_eq!(paths, ["/b", "/c"]);
    let projects = projects.list().await.unwrap();
    let mut paths: Vec<_> = projects.iter().map(|(path, _)| path).collect();
    paths.sort();
    assert_eq!(paths, ["/b", "/c"]);
}

#[tokio::test]
async fn follows_the_conversation_after_a_clear() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let session = session("/a");
    repository.insert(&session).await.unwrap();
    let conversation_id = Uuid::new_v4();
    repository
        .change_conversation(session.id, conversation_id)
        .await
        .unwrap();
    let sessions = repository.list().await.unwrap();
    assert_eq!(sessions[0].claude_session_id, conversation_id);
}

#[tokio::test]
async fn service_stops_interrupted_sessions_and_removes_them() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let interrupted = session("/a");
    repository.insert(&interrupted).await.unwrap();

    let service = start(&dir, &repository).await;
    assert_eq!(
        repository.list().await.unwrap()[0].status,
        SessionStatus::Stopped
    );
    let before = service.list().await.unwrap();
    service.remove(interrupted.id).await.unwrap();
    assert!(service.list().await.unwrap().is_empty());
    assert!(matches!(
        service.remove(interrupted.id).await,
        Err(AppError::SessionNotFound)
    ));
    let size = TerminalSize { cols: 80, rows: 24 };
    assert!(matches!(
        service.resume(interrupted.id, size).await,
        Err(AppError::SessionNotFound)
    ));

    // Comes back with its history.
    service.restore(interrupted.id).await.unwrap();
    assert_eq!(service.list().await.unwrap(), before);
    assert!(matches!(
        service.restore(interrupted.id).await,
        Err(AppError::SessionNotFound)
    ));
    assert!(matches!(
        service.remove(SessionId::generate()).await,
        Err(AppError::SessionNotFound)
    ));
}

#[tokio::test]
async fn reopens_only_a_stopped_session() {
    use SessionStatus::*;
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let session = session("/a");
    repository.insert(&session).await.unwrap();
    let id = session.id;
    let done = StatusChange::now(Done);
    repository.reopen(id, done).await.unwrap();
    assert_eq!(history(&repository, id).await, [Starting]);

    repository.stop_all().await.unwrap();
    repository.reopen(id, done).await.unwrap();
    assert_eq!(history(&repository, id).await, [Starting, Stopped, Done]);
    let found = repository.find(id).await.unwrap().unwrap();
    assert_eq!((found.status, found.ended_at()), (Done, None));
    assert!(repository.has_been(id, Stopped).await.unwrap());
    assert!(!repository.has_been(id, Working).await.unwrap());
    assert_eq!(repository.find(SessionId::generate()).await.unwrap(), None);
}

#[tokio::test]
async fn forgets_the_merge_when_the_session_goes_on() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let (merged, other) = (session("/a"), session("/b"));
    repository.insert(&merged).await.unwrap();
    repository.insert(&other).await.unwrap();
    let merged_at = async |id| repository.find(id).await.unwrap().unwrap().merged_at;

    let now = Utc::now();
    repository.mark_merged(merged.id, now).await.unwrap();
    repository.stop_all().await.unwrap();
    assert_eq!(merged_at(merged.id).await, Some(now));
    assert_eq!(merged_at(other.id).await, None);

    let done = StatusChange::now(SessionStatus::Done);
    repository.reopen(merged.id, done).await.unwrap();
    assert_eq!(merged_at(merged.id).await, None);

    // One that stays open after the merge.
    repository.mark_merged(merged.id, now).await.unwrap();
    repository.change_status(merged.id, done).await.unwrap();
    assert_eq!(merged_at(merged.id).await, Some(now));
    let working = StatusChange::now(SessionStatus::Working);
    repository.change_status(merged.id, working).await.unwrap();
    assert_eq!(merged_at(merged.id).await, None);
}

#[tokio::test]
async fn closes_a_session_along_with_the_ones_it_started() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let started_by = |parent: &Session, path| Session {
        parent_id: Some(parent.id),
        ..session(path)
    };
    let parent = session("/a");
    let child = started_by(&parent, "/b");
    let grandchild = started_by(&child, "/c");
    let other = started_by(&parent, "/d");
    for session in [&parent, &child, &grandchild, &other] {
        repository.insert(session).await.unwrap();
    }
    let service = start(&dir, &repository).await;
    // Only the ones that it started itself.
    assert!(service.close_child(parent.id, grandchild.id).await.is_err());
    assert!(service.close_child(child.id, other.id).await.is_err());
    service.close_child(parent.id, child.id).await.unwrap();
    let left = repository.list().await.unwrap();
    let left: Vec<_> = left.iter().map(|session| session.id).collect();
    assert_eq!(left, [other.id, parent.id]);
    // The plan still knows how it ended.
    assert_eq!(service.every_child(parent.id).await.unwrap().len(), 2);
    assert!(service.close_child(parent.id, child.id).await.is_err());
}

#[tokio::test]
async fn does_not_resume_without_the_folder() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let session = session("/a");
    repository.insert(&session).await.unwrap();
    let service = start(&dir, &repository).await;
    let size = TerminalSize { cols: 80, rows: 24 };
    let resumed = service.resume(session.id, size).await;
    assert!(matches!(resumed, Err(AppError::FolderMissing(_))));
    let unknown = service.resume(SessionId::generate(), size).await;
    assert!(matches!(unknown, Err(AppError::SessionNotFound)));
    assert_eq!(
        repository.list().await.unwrap()[0].status,
        SessionStatus::Stopped
    );
}

#[tokio::test]
async fn keeps_the_report_and_the_plan_of_the_sessions() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let (parent, child) = (session("/a"), session("/b"));
    repository.insert(&parent).await.unwrap();
    repository.insert(&child).await.unwrap();

    let report = Some((Outcome::Failed, "No access."));
    repository.set_report(child.id, report).await.unwrap();
    let found = repository.find(child.id).await.unwrap().unwrap();
    assert_eq!(found.outcome, Some(Outcome::Failed));
    assert_eq!(found.report.as_deref(), Some("No access."));
    repository.set_report(child.id, None).await.unwrap();
    assert_eq!(
        repository.find(child.id).await.unwrap(),
        Some(child.clone())
    );

    let path = dir.path().join("data").join("boughs.db");
    let tasks = TaskRepository::new(database::open(&path).await.unwrap());
    let first = tasks.insert(parent.id, "One", &[]).await.unwrap();
    let second = tasks.insert(parent.id, "Two", &[first]).await.unwrap();
    tasks.set_session(first, child.id).await.unwrap();
    let plan = tasks.list(parent.id).await.unwrap();
    assert_eq!((plan[0].id, plan[0].session_id), (first, Some(child.id)));
    assert_eq!((plan[1].id, &*plan[1].depends_on), (second, &[first][..]));
    assert_eq!(tasks.list(child.id).await.unwrap(), []);
    tasks.delete(first).await.unwrap();
    assert_eq!(tasks.list(parent.id).await.unwrap(), plan[1..]);
}

/// Without a worktree, so that a project can have several.
fn plain_session(path: &str) -> Session {
    Session::new(AgentKind::Claude, None, path.into(), None)
}

#[tokio::test]
async fn keeps_the_place_of_each_session_in_its_project() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let [first, second, other, third] = ["/a", "/a", "/b", "/a"].map(plain_session);
    for session in [&first, &second, &other] {
        repository.insert(session).await.unwrap();
    }
    repository.remove(second.id, Utc::now()).await.unwrap();
    repository.insert(&third).await.unwrap();
    repository.remove(first.id, Utc::now()).await.unwrap();

    let place = async |id| repository.find(id).await.unwrap().unwrap().place;
    assert_eq!(place(other.id).await, 0);
    assert_eq!(place(third.id).await, 2);
    repository.restore(second.id).await.unwrap();
    assert_eq!(place(second.id).await, 1);
}

#[tokio::test]
async fn gives_a_place_to_the_sessions_from_before() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let [first, other, second] = ["/a", "/b", "/a"].map(plain_session);
    for session in [&first, &other, &second] {
        repository.insert(session).await.unwrap();
    }
    repository.remove(first.id, Utc::now()).await.unwrap();

    // As it was before the migration.
    let path = dir.path().join("data").join("boughs.db");
    let pool = database::open(&path).await.unwrap();
    for change in [
        "ALTER TABLE sessions DROP COLUMN place",
        "DELETE FROM _sqlx_migrations WHERE version = 14",
    ] {
        sqlx::query(change).execute(&pool).await.unwrap();
    }
    let sessions = open(&dir).await.list().await.unwrap();
    let places: Vec<_> = sessions.iter().map(|one| (one.id, one.place)).collect();
    assert_eq!(places, [(second.id, 1), (other.id, 0)]);
}
