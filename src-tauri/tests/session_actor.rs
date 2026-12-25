#![cfg(unix)]

use std::time::{Duration, Instant};

use boughs_lib::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        session::{SessionStatus, TerminalSize},
    },
    error::AppError,
    infra::{database, pty, session_actor},
    repositories::session_repository::SessionRepository,
    services::session_service::SessionService,
};
use portable_pty::CommandBuilder;
use tempfile::TempDir;
use tokio::{sync::mpsc::Receiver, time::timeout};

const SIZE: TerminalSize = TerminalSize { cols: 80, rows: 24 };
const LIMIT: Duration = Duration::from_secs(20);

async fn service(dir: &TempDir) -> SessionService {
    let pool = database::open(&dir.path().join("boughs.db")).await.unwrap();
    SessionService::start(SessionRepository::new(pool))
        .await
        .unwrap()
}

fn shell(script: &str) -> pty::PtyProcess {
    let mut command = CommandBuilder::new("/bin/sh");
    command.args(["-c", script]);
    pty::open(command, SIZE).unwrap()
}

async fn read_until(events: &mut Receiver<SessionEvent>, expected: &str) -> String {
    let mut text = String::new();
    timeout(LIMIT, async {
        while !text.contains(expected) {
            match events.recv().await {
                Some(SessionEvent::Output(bytes)) => {
                    text.push_str(&String::from_utf8_lossy(&bytes))
                }
                Some(SessionEvent::Exited { .. }) => {}
                None => panic!("terminou sem {expected:?}: {text:?}"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("tempo esgotado"));
    text
}

async fn exit_code(events: &mut Receiver<SessionEvent>) -> Option<u32> {
    timeout(LIMIT, async {
        loop {
            match events.recv().await {
                Some(SessionEvent::Exited { code }) => return code,
                Some(SessionEvent::Output(_)) => {}
                None => panic!("terminou sem avisar a saída"),
            }
        }
    })
    .await
    .expect("tempo esgotado")
}

#[tokio::test]
async fn writes_resizes_and_reports_exit() {
    let (handle, mut events) = session_actor::spawn(shell(
        "echo pronto; read line; stty size; echo \"li:$line\"; exit 7",
    ));
    read_until(&mut events, "pronto").await;
    handle
        .resize(TerminalSize {
            cols: 101,
            rows: 33,
        })
        .unwrap();
    handle.write("olá\n".into()).unwrap();
    let text = read_until(&mut events, "li:olá").await;
    assert!(text.contains("33 101"), "{text:?}");
    assert_eq!(exit_code(&mut events).await, Some(7));
}

#[tokio::test]
async fn stop_kills_process_that_ignores_hangup() {
    let (handle, mut events) =
        session_actor::spawn(shell("trap '' HUP; echo pronto; while :; do sleep 1; done"));
    read_until(&mut events, "pronto").await;
    let start = Instant::now();
    handle.stop().unwrap();
    exit_code(&mut events).await;
    assert!(start.elapsed() >= Duration::from_secs(2));
}

#[tokio::test]
async fn rejects_unsupported_agent() {
    let dir = TempDir::new().unwrap();
    let service = service(&dir).await;
    let result = service.create(AgentKind::Codex, "/tmp".into(), SIZE).await;
    assert!(matches!(result, Err(AppError::AgentUnavailable("Codex"))));
    assert!(service.list().await.unwrap().is_empty());
}

/// Abre o Claude Code de verdade, sem enviar prompt:
/// `cargo test -- --ignored`
#[tokio::test]
#[ignore = "precisa do Claude Code instalado"]
async fn runs_two_real_claudes_side_by_side() {
    let dir = TempDir::new().unwrap();
    let service = service(&dir).await;
    let path = dir.path().to_string_lossy().into_owned();
    let claude = AgentKind::Claude;
    let (first, mut first_events) = service.create(claude, path.clone(), SIZE).await.unwrap();
    let (second, mut second_events) = service.create(claude, path, SIZE).await.unwrap();
    read_until(&mut first_events, "folder?").await;
    read_until(&mut second_events, "folder?").await;
    assert!(matches!(
        service.remove(first.id).await,
        Err(AppError::SessionRunning)
    ));

    service.stop(first.id).unwrap();
    exit_code(&mut first_events).await;
    let sessions = service.list().await.unwrap();
    assert_eq!(sessions[0].id, second.id);
    assert_eq!(sessions[0].status, SessionStatus::Starting);
    assert_eq!(sessions[1].status, SessionStatus::Stopped);
    service.remove(first.id).await.unwrap();

    service.stop(second.id).unwrap();
    exit_code(&mut second_events).await;
}
