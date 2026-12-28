use std::{sync::Arc, time::Duration};

use boughs_lib::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        session::{SessionId, SessionOverview, SessionStatus, TerminalSize},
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
use tokio::{sync::mpsc::Receiver, time::sleep};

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

/// A real Claude Code at work in a new folder without git.
struct Claude {
    service: Arc<SessionService>,
    id: SessionId,
    folder: TempDir,
    _data: TempDir,
}

impl Claude {
    async fn start(prompt: &str) -> Self {
        let (data, folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let service = start(&data).await;
        let path = folder.path().to_string_lossy().into_owned();
        let (session, events) = service
            .create(AgentKind::Claude, Some(prompt.into()), path, false, SIZE)
            .await
            .unwrap();
        trust(&service, session.id, events);
        Self {
            service,
            id: session.id,
            folder,
            _data: data,
        }
    }

    /// As the user would.
    async fn say(&self, text: &str) {
        self.service
            .write(self.id, text.as_bytes().to_vec())
            .unwrap();
        sleep(Duration::from_secs(1)).await;
        self.service.write(self.id, b"\r".to_vec()).unwrap();
    }

    /// Allows the tools and looks at the sessions, newest first, until `is_over`.
    async fn until(&self, is_over: impl Fn(&[SessionOverview]) -> bool) -> Vec<SessionOverview> {
        let mut sessions = Vec::new();
        for tick in 1..=1200 {
            sleep(Duration::from_millis(200)).await;
            sessions = self.service.list().await.unwrap();
            for overview in &sessions {
                let id = overview.session.id;
                if overview.awaiting_terminal {
                    let events = self.service.attach(id, SIZE).unwrap();
                    trust(&self.service, id, events);
                }
                if overview.session.status == SessionStatus::NeedsYou && tick % 5 == 0 {
                    let _ = self.service.write(id, b"\r".to_vec());
                }
            }
            if is_over(&sessions) {
                return sessions;
            }
        }
        self.service.stop_all();
        panic!("took too long: {sessions:#?}");
    }

    async fn stop(&self) {
        self.service.stop_all();
        sleep(Duration::from_secs(2)).await;
    }
}

/// Reads the output, and says yes if Claude Code asks whether to trust the folder.
fn trust(service: &Arc<SessionService>, id: SessionId, mut events: Receiver<SessionEvent>) {
    let service = service.clone();
    tokio::spawn(async move {
        let mut has_answered = false;
        while let Some(event) = events.recv().await {
            if let SessionEvent::Output(bytes) = event
                && !has_answered
                && String::from_utf8_lossy(&bytes).contains("rust")
            {
                has_answered = true;
                let service = service.clone();
                tokio::spawn(async move {
                    // The first option is no.
                    for key in [b"\x1b[B".as_slice(), b"\r"] {
                        sleep(Duration::from_secs(1)).await;
                        let _ = service.write(id, key.to_vec());
                    }
                });
            }
        }
    });
}

/// The ones that only search are of Claude Code, not sessions of Boughs.
#[tokio::test]
#[ignore = "needs Claude Code installed and signed in"]
async fn follows_the_subagents_of_a_real_claude() {
    let claude = Claude::start(
        "Use the Agent tool to start 2 Explore subagents in parallel, described as 'Cats' and \
         'Dogs'. Each one only answers with one word, without any tool.",
    )
    .await;
    let is_done = |status| status == SessionStatus::Done;
    let sessions = claude
        .until(|sessions| {
            let subagents = &sessions[0].subagents;
            subagents.len() == 2 && subagents.iter().all(|agent| is_done(agent.status))
        })
        .await;
    let mut names: Vec<_> = sessions[0]
        .subagents
        .iter()
        .map(|agent| &agent.name)
        .collect();
    names.sort();
    assert_eq!(names, ["Cats", "Dogs"]);
    // Nothing is left of them.
    let sessions = claude
        .until(|sessions| is_done(sessions[0].session.status) && sessions[0].subagents.is_empty())
        .await;
    assert_eq!(sessions.len(), 1);
    claude.stop().await;
}

#[tokio::test]
#[ignore = "needs Claude Code installed and signed in"]
async fn a_real_claude_keeps_its_subagents_open_until_asked() {
    let claude = Claude::start(
        "Use the Agent tool to run 2 general-purpose subagents in parallel. One creates cats.txt \
         with one line about cats and the other dogs.txt with one line about dogs.",
    )
    .await;
    let is_idle = |overview: &SessionOverview| overview.session.status == SessionStatus::Done;
    let sessions = claude
        .until(|sessions| {
            let (parent, children) = sessions.split_last().unwrap();
            let are_merged = children
                .iter()
                .all(|child| child.session.merged_at.is_some() && child.session.worktree.is_some());
            children.len() == 2
                && are_merged
                && sessions.iter().all(is_idle)
                && parent.subagents.is_empty()
        })
        .await;
    let folder = claude.folder.path();
    assert!(folder.join("cats.txt").exists() && folder.join("dogs.txt").exists());

    // More work goes to a new one.
    claude
        .say("Now one more subagent, that creates birds.txt with one line about birds.")
        .await;
    let old: Vec<_> = sessions
        .iter()
        .map(|overview| overview.session.id)
        .collect();
    claude
        .until(|sessions| {
            let is_merged = |overview: &SessionOverview| overview.session.merged_at.is_some();
            sessions.len() == 4
                && !old.contains(&sessions[0].session.id)
                && sessions[..3].iter().all(is_merged)
                && sessions.iter().all(is_idle)
        })
        .await;

    claude.say("Close the sessions of the subagents.").await;
    let sessions = claude
        .until(|sessions| sessions.len() == 1 && is_idle(&sessions[0]))
        .await;
    assert_eq!(sessions[0].session.id, claude.id);

    // A session from before Boughs started git.
    claude.stop().await;
    std::fs::remove_dir_all(folder.join(".git")).unwrap();
    let events = claude.service.resume(claude.id, SIZE).await.unwrap();
    trust(&claude.service, claude.id, events);
    assert!(folder.join(".git").exists());
    claude.stop().await;
}
