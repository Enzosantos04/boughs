use boughs_lib::{
    domain::{
        agent::AgentKind,
        session::{Session, SessionId, SessionStatus},
    },
    error::AppError,
    infra::database,
    repositories::session_repository::SessionRepository,
    services::session_service::SessionService,
};
use tempfile::TempDir;

async fn open(dir: &TempDir) -> SessionRepository {
    let path = dir.path().join("dados").join("boughs.db");
    SessionRepository::new(database::open(&path).await.unwrap())
}

fn session(path: &str) -> Session {
    Session::new(AgentKind::Claude, path.into())
}

#[tokio::test]
async fn keeps_sessions_after_reopening() {
    let dir = TempDir::new().unwrap();
    let (first, second) = (session("/projetos/ação"), session("/projetos/b"));
    {
        let repository = open(&dir).await;
        repository.insert(&first).await.unwrap();
        repository.insert(&second).await.unwrap();
    }
    let sessions = open(&dir).await.list().await.unwrap();
    assert_eq!(sessions, [second, first]);
}

#[tokio::test]
async fn updates_and_deletes_only_the_given_session() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let (first, second) = (session("/a"), session("/b"));
    repository.insert(&first).await.unwrap();
    repository.insert(&second).await.unwrap();

    repository
        .update_status(first.id, SessionStatus::Stopped)
        .await
        .unwrap();
    let sessions = repository.list().await.unwrap();
    assert_eq!(sessions[0].status, SessionStatus::Starting);
    assert_eq!(sessions[1].status, SessionStatus::Stopped);

    assert!(repository.delete(first.id).await.unwrap());
    assert!(!repository.delete(first.id).await.unwrap());
    assert_eq!(repository.list().await.unwrap(), [second]);
}

#[tokio::test]
async fn service_stops_interrupted_sessions_and_removes_them() {
    let dir = TempDir::new().unwrap();
    let repository = open(&dir).await;
    let interrupted = session("/a");
    repository.insert(&interrupted).await.unwrap();

    let service = SessionService::start(repository.clone()).await.unwrap();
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
