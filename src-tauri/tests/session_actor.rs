#![cfg(unix)]

mod common;

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use boughs_lib::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        session::{SessionOverview, SessionStatus, TerminalSize},
    },
    error::AppError,
    infra::{database, pty, session_actor},
    repositories::{
        session_repository::SessionRepository, settings_repository::SettingsRepository,
        usage_repository::UsageRepository,
    },
    services::{
        notification_service::NotificationService, session_service::SessionService,
        settings_service::SettingsService, usage_service::UsageService,
        worktree_service::WorktreeService,
    },
};
use portable_pty::CommandBuilder;
use tempfile::TempDir;
use tokio::{sync::mpsc::Receiver, time::timeout};

const SIZE: TerminalSize = TerminalSize { cols: 80, rows: 24 };
const LIMIT: Duration = Duration::from_secs(20);

async fn service(dir: &TempDir) -> SessionService {
    let pool = database::open(&dir.path().join("boughs.db")).await.unwrap();
    let worktrees = WorktreeService::new(dir.path().join("worktrees")).into();
    let settings = SettingsService::load(SettingsRepository::new(pool.clone()))
        .await
        .unwrap();
    let settings = Arc::new(settings);
    let notifications = Arc::new(NotificationService::new(settings.clone()).0);
    let usage = UsageService::new(UsageRepository::new(pool.clone()), notifications.clone()).into();
    SessionService::start(
        SessionRepository::new(pool),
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
        .create(AgentKind::Codex, None, "/tmp".into(), true, SIZE)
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
        .create(claude, None, path.clone(), true, SIZE)
        .await
        .unwrap();
    let (second, mut second_events) = service
        .create(claude, prompt, path, true, SIZE)
        .await
        .unwrap();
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
    assert_eq!(sessions[0].session.id, second.id);
    assert_eq!(sessions[0].session.status, SessionStatus::Starting);
    assert_eq!(sessions[1].session.status, SessionStatus::Stopped);
    service.remove(first.id).await.unwrap();

    service.stop(second.id).unwrap();
    exit_code(&mut second_events).await;
}

/// Like the one above, in a folder that is not a repository.
#[tokio::test]
#[ignore = "needs Claude Code installed"]
async fn runs_a_real_claude_in_a_folder_without_git() {
    let (dir, plain) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let service = service(&dir).await;
    let path = plain.path().to_string_lossy().into_owned();
    let (session, mut events) = service
        .create(AgentKind::Claude, None, path.clone(), true, SIZE)
        .await
        .unwrap();
    assert_eq!(session.worktree, None);
    assert_eq!(session.working_dir(), path);
    read_until(&mut events, "rust").await;
    assert!(matches!(
        service.diff(session.id).await,
        Err(AppError::NoWorktree)
    ));

    service.stop(session.id).unwrap();
    exit_code(&mut events).await;
    assert!(!dir.path().join("worktrees").exists());
    assert_eq!(std::fs::read_dir(plain.path()).unwrap().count(), 0);
}

/// Sends two short prompts to the real Claude Code. The repository must be one
/// it already trusts, and it is left with one more branch and one more merge:
/// `BOUGHS_TEST_REPO=/path cargo test -- --ignored`
#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn follows_the_status_of_a_real_claude() {
    use SessionStatus::*;
    let Ok(repo) = std::env::var("BOUGHS_TEST_REPO") else {
        eprintln!("skipped: BOUGHS_TEST_REPO is not set");
        return;
    };
    let dir = TempDir::new().unwrap();
    let service = service(&dir).await;
    let prompt =
        "Use the AskUserQuestion tool to ask me one question, \"Red or blue?\", then reply ok.";
    let (session, mut events) = service
        .create(AgentKind::Claude, Some(prompt.into()), repo, true, SIZE)
        .await
        .unwrap();
    // Nothing else reads the output here, and a full queue would stop Claude.
    let reader = tokio::spawn(async move { exit_code(&mut events).await });

    let waiting = wait_for(&service, NeedsYou).await;
    let merged = service.merge(session.id, None).await;
    assert!(matches!(merged, Err(AppError::AgentBusy)));
    let activity = waiting.activity.unwrap();
    assert_eq!(activity.tool, "AskUserQuestion");
    assert_eq!(activity.detail.as_deref(), Some("Red or blue?"));

    tokio::time::sleep(Duration::from_secs(1)).await;
    service.write(session.id, b"\r".to_vec()).unwrap();
    wait_for(&service, Done).await;
    service.stop(session.id).unwrap();
    reader.await.unwrap();

    let ended = wait_for(&service, Stopped).await;
    let history: Vec<_> = ended.changes.iter().map(|change| change.status).collect();
    assert_eq!(
        history,
        [Starting, Working, NeedsYou, Working, Done, Stopped]
    );

    // The same conversation opens again, waiting for a prompt.
    let mut events = service.resume(session.id, SIZE).await.unwrap();
    assert!(matches!(
        service.resume(session.id, SIZE).await,
        Err(AppError::SessionOpen)
    ));
    read_until(&mut events, "blue?").await;
    let reader = tokio::spawn(async move { exit_code(&mut events).await });
    wait_for(&service, Done).await;
    service
        .write(session.id, b"Reply with just: ok".to_vec())
        .unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    service.write(session.id, b"\r".to_vec()).unwrap();
    wait_for(&service, Working).await;
    wait_for(&service, Done).await;

    // Merging ends the session.
    let file = format!("{}.txt", session.id);
    std::fs::write(Path::new(session.working_dir()).join(file), "").unwrap();
    let message = Some("Add a file".to_string());
    service.merge(session.id, message).await.unwrap();
    reader.await.unwrap();
    let ended = wait_for(&service, Stopped).await;
    assert!(ended.session.merged_at.is_some());

    // The conversation is found even if the history does not say there is one.
    let pool = database::open(&dir.path().join("boughs.db")).await.unwrap();
    sqlx::query("DELETE FROM status_changes WHERE status = 'Working'")
        .execute(&pool)
        .await
        .unwrap();
    let mut events = service.resume(session.id, SIZE).await.unwrap();
    read_until(&mut events, "blue?").await;
    service.stop(session.id).unwrap();
    exit_code(&mut events).await;
    assert_eq!(ended.session.claude_session_id, session.claude_session_id);
}

async fn wait_for(service: &SessionService, status: SessionStatus) -> SessionOverview {
    let mut changes = service.changes();
    timeout(LIMIT, async {
        loop {
            let overview = service.list().await.unwrap().remove(0);
            // The history is saved right after the status changes.
            if overview.session.status == status
                && overview.changes.last().map(|change| change.status) == Some(status)
            {
                return;
            }
            changes.changed().await.unwrap();
        }
    })
    .await
    .ok();
    let last = service.list().await.unwrap().remove(0);
    assert_eq!(last.session.status, status, "{last:?}");
    last
}
