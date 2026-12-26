#![cfg(unix)]

#[allow(dead_code)]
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
        session::{Outcome, SessionOverview, SessionStatus, TerminalSize},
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
const LIMIT: Duration = Duration::from_secs(180);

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

/// A full queue would stop Claude.
fn drain(mut events: Receiver<SessionEvent>) {
    tokio::spawn(async move { while events.recv().await.is_some() {} });
}

/// Runs a real Claude Code with a prompt until it says that all is merged. Only
/// what it asks about the tools of Boughs is allowed. Returns the sessions, the
/// newest first, and the files that ended up in its branch.
async fn orchestrate(prompt: &str) -> Option<(Vec<SessionOverview>, Vec<String>)> {
    let repo = std::env::var("BOUGHS_TEST_REPO").ok();
    orchestrate_in(repo, true, prompt).await
}

async fn orchestrate_in(
    repo: Option<String>,
    separate_copy: bool,
    prompt: &str,
) -> Option<(Vec<SessionOverview>, Vec<String>)> {
    let Some(repo) = repo else {
        eprintln!("skipped: BOUGHS_TEST_REPO is not set");
        return None;
    };
    let dir = TempDir::new().unwrap();
    let service = start(&dir).await;
    let prompt = format!(
        "{prompt}\nUse only the Boughs tools and do no other work yourself. After everything \
         is merged, reply with just: all merged"
    );
    let (parent, events) = service
        .create(AgentKind::Claude, Some(prompt), repo, separate_copy, SIZE)
        .await
        .unwrap();
    drain(events);

    let start = Instant::now();
    let mut seen = Vec::new();
    let sessions = loop {
        sleep(Duration::from_millis(500)).await;
        let sessions = service.list().await.unwrap();
        let now: Vec<_> = sessions
            .iter()
            .map(|overview| (overview.session.status, overview.activity.clone()))
            .collect();
        if now != seen {
            println!("{:>3}s {now:?}", start.elapsed().as_secs());
            seen = now;
        }
        for overview in &sessions {
            let id = overview.session.id;
            if overview.awaiting_terminal {
                drain(service.attach(id, SIZE).unwrap());
            }
            let asks_for_a_tool = overview
                .activity
                .as_ref()
                .is_some_and(|activity| activity.tool.starts_with("mcp__boughs__"));
            if overview.session.status == SessionStatus::NeedsYou && asks_for_a_tool {
                sleep(Duration::from_secs(1)).await;
                service.write(id, b"\r".to_vec()).unwrap();
            }
        }
        let last = sessions.last().unwrap();
        let message = last.last_message.as_deref().unwrap_or_default();
        let is_over = message
            .trim_end_matches('.')
            .eq_ignore_ascii_case("all merged");
        if last.session.status == SessionStatus::Done && is_over {
            break sessions;
        }
        assert!(start.elapsed() < LIMIT, "{sessions:#?}");
    };

    let folder = Path::new(parent.working_dir());
    let files = std::fs::read_dir(folder).unwrap();
    let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let files = files.collect();
    service.stop(parent.id).unwrap();
    while service.status(parent.id) != SessionStatus::Stopped {
        sleep(Duration::from_millis(50)).await;
    }
    Some((sessions, files))
}

// The repository must be one that Claude Code already trusts, and it is left
// with the branches of the sessions:
// `BOUGHS_TEST_REPO=/path cargo test --test orchestration -- --ignored`

#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn a_real_claude_follows_a_plan() {
    let prompt = "Plan two tasks with create_task and carry them out.\n\
        Task A: \"Add one.txt with the text 1 and commit it\".\n\
        Task B, which depends on A: \"Copy one.txt to two.txt and commit it\".";
    let Some((sessions, files)) = orchestrate(prompt).await else {
        return;
    };
    assert_eq!(sessions.len(), 3);
    for child in &sessions[..2] {
        assert_eq!(child.session.outcome, Some(Outcome::Succeeded));
        assert!(child.session.merged_at.is_some());
    }
    assert!(files.contains(&"one.txt".into()) && files.contains(&"two.txt".into()));
}

#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn a_real_claude_joins_the_work_in_the_folder_of_the_user() {
    let repo = std::env::var("BOUGHS_TEST_REPO").ok();
    // Stands for the folder of the user, so that the real one is not changed.
    let data = TempDir::new().unwrap();
    let folder = data.path().join("folder");
    let folder = folder.to_str().unwrap();
    let branch = format!("test-{}", std::process::id());
    if let Some(repo) = &repo {
        let args = ["worktree", "add", "--quiet", "-b", &branch, folder];
        common::git(Path::new(repo), &args);
    }
    let prompt = "Start one session with create_session and the prompt \"Add one.txt with the \
        text 1 and commit it\". When it reports, merge it.";
    let folder = repo.as_ref().map(|_| folder.to_string());
    let Some((sessions, files)) = orchestrate_in(folder.clone(), false, prompt).await else {
        return;
    };
    let (repo, folder) = (repo.unwrap(), folder.unwrap());
    let log = common::git(Path::new(&folder), &["log", "--format=%s", "-1"]);
    common::git(
        Path::new(&repo),
        &["worktree", "remove", "--force", &folder],
    );
    common::git(Path::new(&repo), &["branch", "--quiet", "-D", &branch]);

    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[1].session.worktree, None);
    let copy = sessions[0].session.worktree.as_ref().unwrap();
    assert_eq!(copy.base_branch, branch);
    assert!(sessions[0].session.merged_at.is_some());
    assert!(files.contains(&"one.txt".into()), "{log}");
}

#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn a_real_claude_answers_another_and_opens_it_again() {
    let prompt = "Ask for a word with one session.\n\
        1. create_session with the prompt \"Ask the orchestrator for a word with \
        ask_orchestrator. Then write it to word.txt and commit it\".\n\
        2. When it asks, answer: banana.\n\
        3. When it reports, merge it.\n\
        4. After the merge, send_message to the same session: \"Now add again.txt with the \
        text 2 and commit it\". It opens again by itself.\n\
        5. When it reports, merge it again.";
    let Some((sessions, files)) = orchestrate(prompt).await else {
        return;
    };
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0].session.outcome, Some(Outcome::Succeeded));
    assert!(files.contains(&"word.txt".into()) && files.contains(&"again.txt".into()));
}

#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn a_real_claude_denies_what_holds_up_the_work() {
    let prompt = "Pick a color with one session.\n\
        1. create_session with the prompt \"Use the AskUserQuestion tool to ask for a color, red \
        or blue. Then write it to color.txt and commit it\".\n\
        2. When you are told that it waits for the user, deny_permission with the reason \
        \"There is no need to ask: use red\".\n\
        3. When it reports, merge it.";
    let Some((sessions, files)) = orchestrate(prompt).await else {
        return;
    };
    assert_eq!(sessions.len(), 2);
    assert!(files.contains(&"color.txt".into()));
}

#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn a_real_claude_starts_one_that_starts_another() {
    let prompt = "Start one session, X, with create_session, and merge it when it reports. The \
        prompt of X is the whole text between the lines, with its three steps:\n---\n\
        Delegate one file\n\
        1. Do not write any file. Start one session, Y, with the create_session tool of Boughs \
        and this prompt: \"Run `sleep 15` with the Bash tool in the background and end your turn. \
        When it finishes, add deep.txt with the text 3 and commit it\".\n\
        2. When Y reports, merge it into your branch with merge_session.\n\
        3. Report.\n---";
    let Some((sessions, files)) = orchestrate(prompt).await else {
        return;
    };
    assert_eq!(sessions.len(), 3);
    assert_eq!(sessions[0].session.parent_id, Some(sessions[1].session.id));
    assert!(files.contains(&"deep.txt".into()));
}

#[tokio::test]
#[ignore = "needs Claude Code installed and a trusted repository"]
async fn a_message_waits_for_what_the_user_is_typing() {
    let Ok(repo) = std::env::var("BOUGHS_TEST_REPO") else {
        eprintln!("skipped: BOUGHS_TEST_REPO is not set");
        return;
    };
    let dir = TempDir::new().unwrap();
    let service = start(&dir).await;
    let prompt = "Start a helper with create_session and the prompt \"Report with report_done \
        that there is nothing to do\". Then end your turn. When it reports, reply with just: got it";
    let (parent, events) = service
        .create(AgentKind::Claude, Some(prompt.into()), repo, true, SIZE)
        .await
        .unwrap();
    drain(events);
    let id = parent.id;
    let until = async |what: &str, is_so: &dyn Fn(&[SessionOverview]) -> bool| {
        let start = Instant::now();
        while !is_so(&service.list().await.unwrap()) {
            assert!(start.elapsed() < Duration::from_secs(60), "{what}");
            sleep(Duration::from_millis(100)).await;
        }
    };
    until("asks", &|_| service.status(id) == SessionStatus::NeedsYou).await;
    sleep(Duration::from_secs(1)).await;
    service.write(id, b"\r".to_vec()).unwrap();
    until("starts", &|sessions| sessions.len() == 2).await;
    let child = service.children(id).await.unwrap()[0].session.id;
    drain(service.attach(child, SIZE).unwrap());
    // While it works, the user starts to write the next prompt.
    service.write(id, b"h".to_vec()).unwrap();
    service.write(id, b"i".to_vec()).unwrap();

    until("reports", &|sessions| {
        service.status(child) == SessionStatus::Done
            && service.status(id) == SessionStatus::Done
            && sessions[0].session.outcome.is_some()
    })
    .await;
    sleep(Duration::from_secs(5)).await;
    assert_eq!(service.status(id), SessionStatus::Done);
    service.write(id, b"\x7f".to_vec()).unwrap();
    service.write(id, b"\x7f".to_vec()).unwrap();
    until("is told", &|_| service.status(id) != SessionStatus::Done).await;
    service.stop_all();
    sleep(Duration::from_secs(1)).await;
}
