#![cfg(unix)]

use std::time::{Duration, Instant};

use my_ade_lib::{
    domain::{agent::AgentKind, event::SessionEvent, session::TerminalSize},
    error::AppError,
    infra::{pty, session_actor},
    services::session_service::SessionService,
};
use portable_pty::CommandBuilder;
use tokio::{sync::mpsc::Receiver, time::timeout};

const SIZE: TerminalSize = TerminalSize { cols: 80, rows: 24 };
const LIMIT: Duration = Duration::from_secs(20);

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
    let service = SessionService::default();
    let result = service
        .create(AgentKind::Codex, std::env::temp_dir(), SIZE)
        .await;
    assert!(matches!(result, Err(AppError::AgentUnavailable("Codex"))));
    assert!(service.list().is_empty());
}

/// Abre o Claude Code de verdade, sem enviar prompt:
/// `cargo test -- --ignored --nocapture`
#[tokio::test]
#[ignore = "precisa do Claude Code instalado"]
async fn opens_and_stops_real_claude() {
    let service = SessionService::default();
    let cwd = std::env::temp_dir();
    let (session, mut events) = service.create(AgentKind::Claude, cwd, SIZE).await.unwrap();
    let text = read_until(&mut events, "laude").await;
    println!("{text:?}");
    service.stop(session.id).unwrap();
    println!("saída: {:?}", exit_code(&mut events).await);
}
