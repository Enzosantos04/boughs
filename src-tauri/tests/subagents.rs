use std::{sync::Arc, time::Duration};

use boughs_lib::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        session::{SessionOverview, SessionStatus, TerminalSize},
    },
    infra::database,
    repositories::{
        session_repository::SessionRepository, settings_repository::SettingsRepository,
        task_repository::TaskRepository, usage_repository::UsageRepository,
    },
    services::{
        notification_service::NotificationService, orchestration_service,
        session_service::SessionService, settings_service::SettingsService,
        usage_service::UsageService, worktree_service::WorktreeService,
    },
};
use tempfile::TempDir;
use tokio::{sync::Notify, time::sleep};

const SIZE: TerminalSize = TerminalSize {
    cols: 100,
    rows: 30,
};

async fn start(dir: &TempDir) -> Arc<SessionService> {
    let pool = database::open(&dir.path().join("boughs.db")).await.unwrap();
    let settings = SettingsService::load(SettingsRepository::new(pool.clone()));
    let settings = Arc::new(settings.await.unwrap());
    let notifications = Arc::new(NotificationService::new(settings.clone()).0);
    let usage = UsageService::new(UsageRepository::new(pool.clone()), notifications.clone());
    let tasks = TaskRepository::new(pool.clone());
    let (service, inbox) = SessionService::start(
        SessionRepository::new(pool),
        WorktreeService::new(dir.path().join("worktrees")).into(),
        Arc::default(),
        settings,
        usage.into(),
        notifications,
    )
    .await
    .unwrap();
    let service = Arc::new(service);
    tokio::spawn(orchestration_service::serve(service.clone(), tasks, inbox));
    service
}

/// Sends the prompt to the real Claude Code, in a new folder, and looks at the
/// sessions, newest first, until `is_over`.
async fn run(prompt: &str, is_over: impl Fn(&[SessionOverview]) -> bool) -> Vec<SessionOverview> {
    let (dir, folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let service = start(&dir).await;
    let path = folder.path().to_string_lossy().into_owned();
    let (session, mut events) = service
        .create(AgentKind::Claude, Some(prompt.into()), path, false, SIZE)
        .await
        .unwrap();
    let asks_for_trust = Arc::new(Notify::new());
    let asked = asks_for_trust.clone();
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            if let SessionEvent::Output(bytes) = event
                && String::from_utf8_lossy(&bytes).contains("rust")
            {
                asked.notify_one();
            }
        }
    });
    tokio::spawn({
        let (service, id) = (service.clone(), session.id);
        async move {
            asks_for_trust.notified().await;
            // The first option is no.
            for key in [b"\x1b[B".as_slice(), b"\r"] {
                sleep(Duration::from_secs(1)).await;
                let _ = service.write(id, key.to_vec());
            }
        }
    });
    let mut sessions = Vec::new();
    for tick in 1..=500 {
        sleep(Duration::from_millis(200)).await;
        sessions = service.list().await.unwrap();
        for overview in &sessions {
            let id = overview.session.id;
            if overview.awaiting_terminal {
                let mut events = service.attach(id, SIZE).unwrap();
                tokio::spawn(async move { while events.recv().await.is_some() {} });
            }
            // Whether it may use a tool.
            if overview.session.status == SessionStatus::NeedsYou && tick % 5 == 0 {
                let _ = service.write(id, b"\r".to_vec());
            }
        }
        if is_over(&sessions) {
            break;
        }
    }
    let _ = service.stop(session.id);
    service.stop_all();
    sleep(Duration::from_secs(2)).await;
    sessions
}

/// They are of Claude Code, not sessions of Boughs.
#[tokio::test]
#[ignore = "needs Claude Code installed and signed in"]
async fn follows_the_subagents_of_a_real_claude() {
    let prompt = "Use the Agent tool itself, not Boughs, to start 2 general-purpose subagents in \
                  parallel, described as 'Cats' and 'Dogs'. Each one only answers with one word.";
    let are_done = |sessions: &[SessionOverview]| {
        let subagents = &sessions[0].subagents;
        let is_done = |status| status == SessionStatus::Done;
        subagents.len() == 2 && subagents.iter().all(|agent| is_done(agent.status))
    };
    let sessions = run(prompt, are_done).await;
    assert!(are_done(&sessions), "{sessions:#?}");
    let mut names: Vec<_> = sessions[0]
        .subagents
        .iter()
        .map(|agent| &agent.name)
        .collect();
    names.sort();
    assert_eq!(names, ["Cats", "Dogs"]);
}
