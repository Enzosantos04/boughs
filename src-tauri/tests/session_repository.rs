use boughs_lib::{
    domain::{
        agent::AgentKind,
        session::{Session, SessionId, SessionStatus, StatusChange},
        worktree::Worktree,
    },
    error::AppError,
    infra::database,
    repositories::session_repository::SessionRepository,
    services::{session_service::SessionService, worktree_service::WorktreeService},
};
use chrono::Utc;
use tempfile::TempDir;
use uuid::Uuid;

async fn open(dir: &TempDir) -> SessionRepository {
    let path = dir.path().join("data").join("boughs.db");
    SessionRepository::new(database::open(&path).await.unwrap())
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

fn change(status: SessionStatus) -> StatusChange {
    StatusChange {
        status,
        at: Utc::now(),
    }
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
    let (first, second) = (session("/projects/café"), session("/projects/b"));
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
        .change_status(first.id, change(SessionStatus::Stopped))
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

    let last = change(NeedsYou);
    for change in [change(Working), last] {
        repository.change_status(first.id, change).await.unwrap();
    }
    let changes = repository.status_changes().await.unwrap();
    assert_eq!(changes[&first.id].last(), Some(&last));

    repository.stop_all().await.unwrap();
    let late = change(Working);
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

    let service = SessionService::start(
        repository.clone(),
        WorktreeService::new(dir.path().join("worktrees")),
    )
    .await
    .unwrap();
    assert_eq!(
        repository.list().await.unwrap()[0].status,
        SessionStatus::Stopped
    );
    service.remove(interrupted.id).await.unwrap();
    assert!(service.list().await.unwrap().is_empty());
    assert!(matches!(
        service.remove(SessionId::generate()).await,
        Err(AppError::SessionNotFound)
    ));
}
