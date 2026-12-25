#![cfg(unix)]

mod common;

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
    services::{session_service::SessionService, worktree_service::WorktreeService},
};
use portable_pty::CommandBuilder;
use tempfile::TempDir;
use tokio::{sync::mpsc::Receiver, time::timeout};

const SIZE: TerminalSize = TerminalSize { cols: 80, rows: 24 };
const LIMIT: Duration = Duration::from_secs(20);

async fn service(dir: &TempDir) -> SessionService {
    let pool = database::open(&dir.path().join("boughs.db")).await.unwrap();
    let worktrees = WorktreeService::new(dir.path().join("worktrees"));
    SessionService::start(SessionRepository::new(pool), worktrees)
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
                None => panic!("ended without {expected:?}: {text:?}"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {expected:?}: {text:?}"));
    text
}

async fn exit_code(events: &mut Receiver<SessionEvent>) -> Option<u32> {
    timeout(LIMIT, async {
        loop {
            match events.recv().await {
                Some(SessionEvent::Exited { code }) => return code,
                Some(SessionEvent::Output(_)) => {}
                None => panic!("ended without reporting the exit"),
            }
        }
    })
    .await
    .expect("timed out")
}

#[tokio::test]
async fn writes_resizes_and_reports_exit() {
    let (handle, mut events) = session_actor::spawn(shell(
        "echo ready; read line; stty size; echo \"got:$line\"; exit 7",
    ));
    read_until(&mut events, "ready").await;
    handle
        .resize(TerminalSize {
            cols: 101,
            rows: 33,
        })
        .unwrap();
    handle.write("héllo\n".into()).unwrap();
    let text = read_until(&mut events, "got:héllo").await;
    assert!(text.contains("33 101"), "{text:?}");
    assert_eq!(exit_code(&mut events).await, Some(7));
}

#[tokio::test]
async fn stop_kills_process_that_ignores_hangup() {
    let (handle, mut events) =
        session_actor::spawn(shell("trap '' HUP; echo ready; while :; do sleep 1; done"));
    read_until(&mut events, "ready").await;
    let start = Instant::now();
    handle.stop().unwrap();
    exit_code(&mut events).await;
    assert!(start.elapsed() >= Duration::from_secs(2));
}

#[tokio::test]
async fn rejects_unsupported_agent() {
    let dir = TempDir::new().unwrap();
    let service = service(&dir).await;
    let result = service
        .create(AgentKind::Codex, None, "/tmp".into(), SIZE)
        .await;
    assert!(matches!(result, Err(AppError::AgentUnavailable("Codex"))));
    assert!(service.list().await.unwrap().is_empty());
}

/// Opens the real Claude Code, without sending a prompt:
/// `cargo test -- --ignored`
#[tokio::test]
#[ignore = "needs Claude Code installed"]
async fn runs_two_real_claudes_side_by_side() {
    let dir = TempDir::new().unwrap();
    let service = service(&dir).await;
    let repo = common::repository();
    let path = repo.path().to_string_lossy().into_owned();
    let claude = AgentKind::Claude;
    // Never sent: Claude waits for an answer about the repository first.
    let prompt = Some("--not-an-option".to_string());
    let (first, mut first_events) = service
        .create(claude, None, path.clone(), SIZE)
        .await
        .unwrap();
    let (second, mut second_events) = service.create(claude, prompt, path, SIZE).await.unwrap();
    // In a worktree, Claude asks about the original repository and not the folder.
    let question = "Trust this repository?";
    read_until(&mut first_events, question).await;
    read_until(&mut second_events, question).await;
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
