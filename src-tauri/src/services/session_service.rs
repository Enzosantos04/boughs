use std::{
    collections::{HashMap, HashSet},
    mem,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use chrono::Utc;
use tokio::{
    sync::{RwLock, RwLockReadGuard, RwLockWriteGuard, mpsc, watch},
    time::{sleep, timeout},
};
use uuid::Uuid;

use crate::{
    domain::{
        agent::AgentKind,
        diff::{Diff, FileDiff},
        event::SessionEvent,
        hook::{HookEvent, HookNotice, SessionReport, ToolUse},
        mailbox::{Draft, Mail, Mailbox},
        orchestration::{News, Reminder, ToolAccess, ToolRequest},
        round::{Finished, Rounds, Standing},
        session::{
            Activity, Outcome, Session, SessionId, SessionOverview, SessionStatus, StatusChange,
            SubagentOverview, TerminalSize,
        },
        status_tracker::StatusTracker,
        subagents::Subagents,
        worktree::{KeepReason, StoredWorktree, Worktree},
    },
    error::AppError,
    infra::{
        claude::{self, Conversation},
        executables::ClaudeExecutable,
        hook_server::HookServer,
        pty,
        session_actor::{self, SessionHandle},
    },
    repositories::session_repository::SessionRepository,
    services::{
        blocking,
        claude_service::ClaudeService,
        notification_service::NotificationService,
        settings_service::SettingsService,
        usage_service::UsageService,
        worktree_service::{self, WorktreeService},
    },
};

const EVENT_QUEUE: usize = 64;
/// Of a session that another one started, until its terminal is shown.
const FIRST_SIZE: TerminalSize = TerminalSize {
    cols: 100,
    rows: 30,
};
/// How long Claude Code has to take a message typed in its terminal.
const MESSAGE_TIMEOUT: Duration = Duration::from_secs(15);
/// How long the user has to answer a session before the one that started it knows.
const USER_TIMEOUT: Duration = Duration::from_secs(30);
/// How long Claude Code has to take the first prompt.
const START_TIMEOUT: Duration = Duration::from_secs(60);
/// How long a session that closes has to end.
const EXIT_TIMEOUT: Duration = Duration::from_secs(10);
const EXIT_CHECK: Duration = Duration::from_millis(50);
/// How long the sessions of a project have to end when it is removed.
const END_TIMEOUT: Duration = Duration::from_secs(10);
const ESCAPE: &[u8] = b"\x1b";

/// A session with a live process. The rest exist only in the database.
struct Running {
    handle: SessionHandle,
    tracker: StatusTracker,
    subagents: Subagents,
    conversation_id: Uuid,
    parent_id: Option<SessionId>,
    draft: Draft,
    /// Boughs pressed Esc to make it take a message.
    interrupted: bool,
    /// It said that its work ended, and the one that started it does not know yet.
    has_report: bool,
    /// It asked something to the one that started it.
    is_asking: bool,
    /// It has work from the one that started it.
    owes_report: bool,
    reminder: Reminder,
    /// The one that started it wants it to end.
    is_dismissed: bool,
}

impl Running {
    fn apply(&mut self, notice: HookNotice) {
        match notice.event {
            HookEvent::PromptSubmitted => {
                self.draft.settle();
                self.is_asking = false;
            }
            HookEvent::TurnFinished { .. } | HookEvent::TurnFailed { .. } => {
                self.draft.settle();
                self.interrupted = false;
            }
            HookEvent::Interrupted => {
                if !mem::take(&mut self.interrupted) {
                    self.draft.bring_back();
                }
            }
            _ => {}
        }
        self.subagents.apply(&notice);
        self.tracker.apply(notice);
    }

    /// Whether the one that started it still has something to wait for. What runs
    /// in the background only counts until the report: a server may stay.
    fn is_at_work(&self) -> bool {
        self.tracker.status().is_busy()
            || (self.owes_report && !self.tracker.background().is_empty())
    }

    /// Whether its own work is not over yet.
    fn goes_on(&self) -> bool {
        // Claude Code wakes a session when what it left in the background ends.
        self.is_at_work() || (self.parent_id.is_none() && !self.tracker.background().is_empty())
    }

    /// Whether a message can be typed in its terminal.
    fn takes_mail(&self) -> bool {
        // In a permission request, the Enter at the end would accept it.
        !self.tracker.status().is_busy() && self.draft.is_empty()
    }
}

/// Something to save, in the order it happened.
enum Update {
    Status(SessionId, StatusChange),
    Finished(SessionId, Finished),
    Conversation(SessionId, Uuid),
    /// Lives only in memory, but the interface shows it.
    Activity,
}

/// What the service shares with its background tasks. Each mutex guards only
/// its map and is never held across an `await`.
struct Shared {
    repository: SessionRepository,
    hooks: HookServer,
    running: Mutex<HashMap<SessionId, Running>>,
    /// Output of the sessions whose terminal has not been shown yet.
    unattached: Mutex<HashMap<SessionId, mpsc::Receiver<SessionEvent>>>,
    /// Locked after `running`, never before.
    mail: Mutex<HashMap<SessionId, Mailbox>>,
    /// Locked after `running`, never before.
    rounds: Mutex<Rounds>,
    news: mpsc::UnboundedSender<NewsOfChild>,
    updates: mpsc::UnboundedSender<Update>,
    changed: watch::Sender<()>,
}

/// The session to tell, the one that it started and what happened to that one.
type NewsOfChild = (SessionId, SessionId, News);

/// What the orchestration service has to deal with.
pub struct Inbox {
    /// What the sessions ask through the tools of Boughs.
    pub calls: mpsc::Receiver<ToolRequest>,
    /// About the sessions that others started. After each one, call `told`.
    pub news: mpsc::UnboundedReceiver<NewsOfChild>,
}

pub struct SessionService {
    shared: Arc<Shared>,
    worktrees: Arc<WorktreeService>,
    claude: Arc<ClaudeService>,
    settings: Arc<SettingsService>,
    /// Read while a session opens, and written while a project is removed.
    opening: RwLock<()>,
}

impl SessionService {
    /// Also fixes sessions that were still open if the app did not close properly.
    pub async fn start(
        repository: SessionRepository,
        worktrees: Arc<WorktreeService>,
        claude: Arc<ClaudeService>,
        settings: Arc<SettingsService>,
        usage: Arc<UsageService>,
        notifications: Arc<NotificationService>,
    ) -> Result<(Self, Inbox), AppError> {
        repository.stop_all().await?;
        let (hooks, reports, calls) = HookServer::start().await?;
        let (updates_tx, updates_rx) = mpsc::unbounded_channel();
        let (news_tx, news) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            repository,
            hooks,
            running: Mutex::default(),
            unattached: Mutex::default(),
            mail: Mutex::default(),
            rounds: Mutex::default(),
            news: news_tx,
            updates: updates_tx,
            changed: watch::Sender::new(()),
        });
        tokio::spawn(follow(shared.clone(), usage, reports));
        tokio::spawn(save(shared.clone(), notifications, updates_rx));
        tokio::spawn(deliver(shared.clone()));
        let service = Self {
            shared,
            worktrees,
            claude,
            settings,
            opening: RwLock::default(),
        };
        Ok((service, Inbox { calls, news }))
    }

    /// Notified whenever `list` has something new.
    pub fn changes(&self) -> watch::Receiver<()> {
        self.shared.changed.subscribe()
    }

    /// With `separate_copy`, it gets its own worktree and branch. Without it, it
    /// works right in the folder. A folder without git gets it first, if it can.
    pub async fn create(
        &self,
        agent: AgentKind,
        prompt: Option<String>,
        folder: String,
        separate_copy: bool,
        size: TerminalSize,
    ) -> Result<(Session, mpsc::Receiver<SessionEvent>), AppError> {
        if !agent.is_supported() {
            return Err(AppError::AgentUnavailable(agent.name()));
        }

        let _opening = self.opening.read().await;
        // Before the worktree, so a missing Claude leaves nothing to undo.
        let claude = self.claude.executable().await?;
        self.start_git(&folder).await?;
        let (repo_path, worktree) = if separate_copy && !worktree_service::is_plain(&folder).await?
        {
            let (repo_path, worktree) = self.worktrees.create(folder, prompt.as_deref()).await?;
            (repo_path, Some(worktree))
        } else {
            (self.worktrees.project(folder).await?.path, None)
        };
        let session = Session::new(agent, prompt, repo_path.clone(), worktree);
        let events = self.open_new(claude, &session, repo_path, size).await?;
        Ok((session, events))
    }

    /// Gives git to a folder without it, if it can.
    async fn start_git(&self, folder: &str) -> Result<(), AppError> {
        if let Some((from, to)) = self.worktrees.start_git(folder).await?
            && from != to
        {
            self.shared.repository.move_project(&from, &to).await?;
        }
        Ok(())
    }

    /// Starts a session for another one, from the branch of that one. Its
    /// terminal waits for `attach`.
    pub async fn create_child(
        &self,
        parent: SessionId,
        prompt: String,
    ) -> Result<SessionId, AppError> {
        let prompt = filled(&prompt)?.to_string();
        let _opening = self.opening_for(parent).await?;
        // It is working, so it took a prompt. The hooks also ask the user.
        if self.shared.prompts(parent) == Some(0) {
            return Err(refused(
                "The hooks of Claude Code are off, and Boughs needs them to tell you about \
                 other sessions. The user can turn them on by removing `disableAllHooks` from \
                 the Claude Code settings.",
            ));
        }
        let parent = self.find(parent).await?;
        let folder = parent.working_dir().to_string();
        if worktree_service::is_plain(&folder).await? {
            return Err(AppError::NoWorktree);
        }
        let repo_path = parent.repo_path;
        let claude = self.claude.executable().await?;
        let worktree = self
            .worktrees
            .create_from(repo_path.clone(), folder.clone(), &prompt)
            .await?;
        let session = Session {
            parent_id: Some(parent.id),
            ..Session::new(parent.agent, Some(prompt), repo_path, worktree)
        };
        let events = self.open_new(claude, &session, folder, FIRST_SIZE).await?;
        self.show_later(session.id, events);
        // It has to wait for this one before it reports.
        self.shared
            .update(parent.id, |session| session.reminder.set(false));
        Ok(session.id)
    }

    /// Before a session opens another one. It may have ended while a project was
    /// being removed.
    async fn opening_for(&self, parent: SessionId) -> Result<RwLockReadGuard<'_, ()>, AppError> {
        let opening = self.opening.read().await;
        self.handle(parent)?;
        Ok(opening)
    }

    fn show_later(&self, id: SessionId, events: mpsc::Receiver<SessionEvent>) {
        self.shared.unattached().insert(id, events);
        self.shared.changed.send_replace(());
        tokio::spawn(tell_if_not_started(self.shared.clone(), id));
    }

    /// The output of a session that another one started, since its beginning.
    /// Only the first call gets it.
    pub fn attach(
        &self,
        id: SessionId,
        size: TerminalSize,
    ) -> Result<mpsc::Receiver<SessionEvent>, AppError> {
        let events = self.shared.unattached().remove(&id);
        let events = events.ok_or(AppError::SessionNotFound)?;
        // It may have ended already.
        let _ = self.resize(id, size);
        Ok(events)
    }

    /// Saves a session and starts it. If it cannot, nothing is left behind.
    /// `base_folder` is on its base branch.
    async fn open_new(
        &self,
        claude: &ClaudeExecutable,
        session: &Session,
        base_folder: String,
        size: TerminalSize,
    ) -> Result<mpsc::Receiver<SessionEvent>, AppError> {
        let repository = &self.shared.repository;
        let opened = match repository.insert(session).await {
            Ok(()) => self.open(claude, session, Conversation::New, size).await,
            Err(error) => Err(error),
        };
        if opened.is_err() {
            // The error that matters to the user is the first one.
            let _ = repository.delete(session.id).await;
            if let Some(worktree) = session.worktree.clone() {
                let _ = self.worktrees.discard(base_folder, worktree).await;
            }
        }
        opened
    }

    /// Opens a session that has ended, in the same folder and conversation.
    pub async fn resume(
        &self,
        id: SessionId,
        size: TerminalSize,
    ) -> Result<mpsc::Receiver<SessionEvent>, AppError> {
        let _opening = self.opening.read().await;
        self.reopen(id, size, None).await
    }

    /// If there is a `message`, the session goes on with it.
    async fn reopen(
        &self,
        id: SessionId,
        size: TerminalSize,
        message: Option<String>,
    ) -> Result<mpsc::Receiver<SessionEvent>, AppError> {
        let repository = &self.shared.repository;
        let mut session = self.find(id).await?;
        if self.shared.running().contains_key(&id) {
            return Err(AppError::SessionOpen);
        }
        // It may have been deleted to free up space.
        if let Some(worktree) = session.worktree.clone() {
            let repo_path = session.repo_path.clone();
            self.worktrees.restore(repo_path, worktree).await?;
        } else {
            self.start_git(&session.repo_path).await?;
            // The path may be written in another way now.
            session = self.find(id).await?;
        }
        let folder = session.working_dir().to_string();
        if !blocking({
            let folder = folder.clone();
            move || Ok(Path::new(&folder).is_dir())
        })
        .await?
        {
            return Err(AppError::FolderMissing(folder));
        }
        let claude = self.claude.executable().await?;

        // Without a prompt there is no conversation to go back to, so it starts over.
        // The history does not tell if the hooks are off or did not exist yet.
        let conversation_id = session.claude_session_id;
        let has_conversation = repository.has_been(id, SessionStatus::Working).await?
            || blocking(move || Ok(claude::has_conversation(conversation_id))).await?;
        let (conversation, status) = match message {
            message if !has_conversation => {
                // After the first prompt, which it never took.
                if let Some(text) = message {
                    self.shared.post(
                        id,
                        Mail {
                            text,
                            request: None,
                        },
                    );
                }
                (Conversation::New, SessionStatus::Starting)
            }
            None => (Conversation::Resumed(None), SessionStatus::Done),
            message => (Conversation::Resumed(message), SessionStatus::Starting),
        };
        session.status = status;
        repository.reopen(id, StatusChange::now(status)).await?;
        let opened = self.open(claude, &session, conversation, size).await;
        if opened.is_err() {
            let stopped = StatusChange::now(SessionStatus::Stopped);
            let _ = repository.change_status(id, stopped).await;
        }
        opened
    }

    /// Starts the process of a session that is already saved.
    async fn open(
        &self,
        claude: &ClaudeExecutable,
        session: &Session,
        conversation: Conversation,
        size: TerminalSize,
    ) -> Result<mpsc::Receiver<SessionEvent>, AppError> {
        let is_child = session.parent_id.is_some();
        let settings = self.settings.current().await;
        let starts_others = settings.orchestration
            // The others need a branch to start from and to go back to.
            && !worktree_service::is_plain(session.working_dir()).await?
            && self.level(session).await? < settings.orchestration_levels;
        // Opened by the user, it has nothing new to do.
        let owes_report = is_child && !matches!(conversation, Conversation::Resumed(None));
        let reminder = Reminder::default();
        reminder.set(owes_report);
        let tools = (is_child || starts_others).then(|| ToolAccess {
            starts_others,
            is_child,
            settings_files: claude::settings_files(session),
            reminder: reminder.clone(),
        });
        let hooks = self.shared.hooks.open(session.id, tools);
        let draft = match conversation {
            // Claude Code may ask something about it before it takes a message.
            Conversation::Resumed(None) => Draft::unknown(),
            _ => Draft::default(),
        };
        // From its last run, if nobody saw it.
        self.shared.unattached().remove(&session.id);
        let process = blocking({
            let (claude, session) = (claude.clone(), session.clone());
            move || {
                pty::open(
                    claude::command(&claude, &session, conversation, &hooks),
                    size,
                )
            }
        })
        .await
        .inspect_err(|_| self.shared.hooks.close(session.id))?;

        let (handle, actor_events) = session_actor::spawn(process);
        self.shared.running().insert(
            session.id,
            Running {
                handle,
                tracker: StatusTracker::starting_as(session.status),
                subagents: Subagents::default(),
                conversation_id: session.claude_session_id,
                parent_id: session.parent_id,
                draft,
                interrupted: false,
                has_report: false,
                is_asking: false,
                owes_report,
                reminder,
                is_dismissed: false,
            },
        );
        let (events_tx, events_rx) = mpsc::channel(EVENT_QUEUE);
        tokio::spawn(relay(
            session.id,
            self.shared.clone(),
            actor_events,
            events_tx,
        ));
        Ok(events_rx)
    }

    /// How many sessions there are between this one and the user.
    async fn level(&self, session: &Session) -> Result<u8, AppError> {
        let mut level = 0;
        let mut parent = session.parent_id;
        while let Some(id) = parent {
            level += 1;
            // The user may have taken it off the list.
            let session = self.shared.repository.find(id).await?;
            parent = session.and_then(|session| session.parent_id);
        }
        Ok(level)
    }

    /// Newest first.
    pub async fn list(&self) -> Result<Vec<SessionOverview>, AppError> {
        let sessions = self.shared.repository.list().await?;
        let mut changes = self.shared.repository.status_changes().await?;
        let running = self.shared.running();
        let unattached = self.shared.unattached();
        let overviews = sessions.into_iter().map(|mut session| {
            let open = running.get(&session.id);
            let tracker = open.map(|running| &running.tracker);
            // No process means no open session, even if the database does not know yet.
            session.status = tracker.map_or(SessionStatus::Stopped, StatusTracker::status);
            let activity = tracker
                .and_then(StatusTracker::activity)
                .map(|tool| activity_of(tool, &session));
            let subagents = open.map(|running| subagents_of(running, &session));
            SessionOverview {
                changes: changes.remove(&session.id).unwrap_or_default(),
                activity,
                failure: tracker.and_then(StatusTracker::failure).map(str::to_string),
                last_message: tracker
                    .and_then(StatusTracker::last_message)
                    .map(str::to_string),
                background: tracker
                    .map(|tracker| tracker.background().to_vec())
                    .unwrap_or_default(),
                subagents: subagents.unwrap_or_default(),
                awaiting_terminal: unattached.contains_key(&session.id),
                session,
            }
        });
        Ok(overviews.collect())
    }

    /// The sessions that another one started, even the ones off the list.
    pub async fn every_child(&self, parent: SessionId) -> Result<Vec<Session>, AppError> {
        // They always have a worktree.
        let mut sessions = self.shared.repository.with_worktree().await?;
        sessions.retain(|session| session.parent_id == Some(parent));
        for session in &mut sessions {
            session.status = self.status(session.id);
        }
        Ok(sessions)
    }

    /// The sessions that another one started, newest first.
    pub async fn children(&self, parent: SessionId) -> Result<Vec<SessionOverview>, AppError> {
        let mut sessions = self.list().await?;
        sessions.retain(|overview| overview.session.parent_id == Some(parent));
        Ok(sessions)
    }

    pub async fn child(
        &self,
        parent: SessionId,
        id: SessionId,
    ) -> Result<SessionOverview, AppError> {
        let children = self.children(parent).await?;
        let child = children.into_iter().find(|child| child.session.id == id);
        child.ok_or(AppError::SessionNotFound)
    }

    pub fn status(&self, id: SessionId) -> SessionStatus {
        let running = self.shared.running();
        running
            .get(&id)
            .map_or(SessionStatus::Stopped, |running| running.tracker.status())
    }

    pub async fn diff(&self, id: SessionId) -> Result<Diff, AppError> {
        let worktree = self.changed(id).await?;
        self.worktrees.diff(worktree).await
    }

    pub async fn file_diff(
        &self,
        id: SessionId,
        path: String,
        old_path: Option<String>,
    ) -> Result<FileDiff, AppError> {
        let worktree = self.changed(id).await?;
        self.worktrees.file_diff(worktree, path, old_path).await
    }

    /// Merges the session into its base branch and ends it. The branch and the
    /// folder stay, so it can be resumed. `message` is for the changes that are
    /// not in a commit yet.
    pub async fn merge(&self, id: SessionId, message: Option<String>) -> Result<(), AppError> {
        let (repo_path, worktree) = self.worktree(id).await?;
        self.merge_into(repo_path, id, worktree, message).await?;
        if let Some(session) = self.shared.running().get_mut(&id) {
            session.is_dismissed = true;
            let _ = session.handle.stop();
        }
        Ok(())
    }

    /// Merges a session into the branch of the one that started it. It stays
    /// open, for the user to look at.
    pub async fn merge_child(
        &self,
        parent: SessionId,
        id: SessionId,
        message: Option<String>,
    ) -> Result<(), AppError> {
        let child = self.child(parent, id).await?;
        if self.shared.has_mail(id) {
            return Err(AppError::AgentBusy);
        }
        // Tests or a subagent, for instance. A server may stay after the report.
        if child.session.outcome.is_none() && !child.background.is_empty() {
            return Err(AppError::Refused(format!(
                "The session has not reported yet and still runs in the background: {}. \
                 End your turn and wait for its report, or send it a message.",
                child.background.join(", ")
            )));
        }
        let base = self.find(parent).await?.working_dir().to_string();
        let (_, worktree) = self.worktree(id).await?;
        self.merge_into(base, id, worktree, message).await
    }

    /// Ends a session that another one started and takes it off the list, along
    /// with the ones it started. Their branches and folders stay.
    pub async fn close_child(&self, parent: SessionId, id: SessionId) -> Result<(), AppError> {
        self.child(parent, id).await?;
        let sessions = self.shared.repository.list().await?;
        let mut family = vec![id];
        let mut next = 0;
        while let Some(&id) = family.get(next) {
            let started = sessions.iter().filter(|other| other.parent_id == Some(id));
            family.extend(started.map(|session| session.id));
            next += 1;
        }
        for id in &family {
            self.shared.dismiss(*id);
        }
        let ended = async {
            while family.iter().any(|id| self.is_open(*id)) {
                sleep(EXIT_CHECK).await;
            }
        };
        if timeout(EXIT_TIMEOUT, ended).await.is_err() {
            return Err(refused("The session is still ending. Try again."));
        }
        for id in family {
            self.shared.repository.remove(id, Utc::now()).await?;
        }
        self.shared.changed.send_replace(());
        Ok(())
    }

    fn is_open(&self, id: SessionId) -> bool {
        self.shared.running().contains_key(&id)
    }

    /// `folder` is on the base branch.
    async fn merge_into(
        &self,
        folder: String,
        id: SessionId,
        worktree: Worktree,
        message: Option<String>,
    ) -> Result<(), AppError> {
        // With sessions of its own at work, there is more to come.
        if self.status(id).is_busy() || self.shared.has_busy_children(id) {
            return Err(AppError::AgentBusy);
        }
        self.worktrees.merge(folder, worktree, message).await?;
        self.shared.repository.mark_merged(id, Utc::now()).await?;
        self.shared.changed.send_replace(());
        Ok(())
    }

    pub async fn find(&self, id: SessionId) -> Result<Session, AppError> {
        self.shared
            .repository
            .find(id)
            .await?
            .ok_or(AppError::SessionNotFound)
    }

    /// What the diff of a session looks at. Without its own copy, it is all that
    /// is not in a commit in the folder, no matter who changed it.
    async fn changed(&self, id: SessionId) -> Result<Worktree, AppError> {
        let session = self.find(id).await?;
        if let Some(worktree) = session.worktree {
            return Ok(worktree);
        }
        if worktree_service::is_plain(&session.repo_path).await? {
            return Err(AppError::NoWorktree);
        }
        self.worktrees.in_place(session.repo_path).await
    }

    /// The repository and the worktree of a session.
    async fn worktree(&self, id: SessionId) -> Result<(String, Worktree), AppError> {
        let session = self.find(id).await?;
        let worktree = session.worktree.ok_or(AppError::NoWorktree)?;
        Ok((session.repo_path, worktree))
    }

    /// What the user types in the terminal.
    pub fn write(&self, id: SessionId, data: Vec<u8>) -> Result<(), AppError> {
        let answers = may_answer(&data);
        let mut was_cleared = false;
        if let Some(session) = self.shared.running().get_mut(&id)
            // Before the first prompt and in a request, the keys are answers.
            && !matches!(
                session.tracker.status(),
                SessionStatus::Starting | SessionStatus::NeedsYou
            )
        {
            let had_draft = !session.draft.is_empty();
            session.draft.press(&data);
            was_cleared = had_draft && session.draft.is_empty();
        }
        self.handle(id)?.write(data)?;
        if answers {
            self.shared.update(id, |session| session.tracker.answer());
        }
        if was_cleared {
            // There may be mail for it.
            self.shared.changed.send_replace(());
        }
        Ok(())
    }

    /// Gives a message to a session that another one started: now, if it is
    /// waiting for one, or when its turn ends. With `interrupt`, its turn ends
    /// now. If it has ended, it opens again.
    pub async fn message_child(
        &self,
        parent: SessionId,
        id: SessionId,
        message: &str,
        interrupt: bool,
    ) -> Result<(), AppError> {
        let text = format!("Message from the orchestrator:\n\n{}", filled(message)?);
        self.child(parent, id).await?;
        // Esc would answer for the user.
        if interrupt && self.status(id) == SessionStatus::NeedsYou {
            return Err(refused(
                "The session waits for the user. To deny what it asks, call deny_permission.",
            ));
        }
        // It has more to do now.
        self.shared.repository.set_report(id, None).await?;
        let is_open = {
            let mut running = self.shared.running();
            let session = running.get_mut(&id);
            if let Some(session) = session {
                session.has_report = false;
                session.is_asking = false;
                session.owes_report = true;
                self.shared.mail().entry(id).or_default().add(Mail {
                    text: text.clone(),
                    request: None,
                });
                if interrupt && session.tracker.status() == SessionStatus::Working {
                    session.interrupted = true;
                    session.handle.write(ESCAPE.to_vec())?;
                }
                true
            } else {
                false
            }
        };
        if is_open {
            self.shared.changed.send_replace(());
        } else {
            let _opening = self.opening_for(parent).await?;
            let events = self.reopen(id, FIRST_SIZE, clean(&text)).await?;
            self.show_later(id, events);
        }
        Ok(())
    }

    /// Denies what a session that another one started asks the user.
    pub async fn deny_child(
        &self,
        parent: SessionId,
        id: SessionId,
        reason: &str,
    ) -> Result<(), AppError> {
        self.child(parent, id).await?;
        let reason = format!(
            "The orchestrator denied this, not the user. {}",
            filled(reason)?
        );
        let tool = {
            let running = self.shared.running();
            let session = running.get(&id).ok_or(AppError::SessionClosed)?;
            let is_waiting = session.tracker.request().is_some();
            session.tracker.activity().filter(|_| is_waiting).cloned()
        };
        if !tool.is_some_and(|tool| self.shared.hooks.deny(id, &tool, reason)) {
            return Err(refused("The session is not asking for permission anymore."));
        }
        self.shared.update(id, |session| session.tracker.deny());
        Ok(())
    }

    /// A session that another one started asks it something. Returns that one.
    pub async fn ask_parent(&self, id: SessionId) -> Result<SessionId, AppError> {
        let parent = self.find(id).await?.parent_id;
        let parent = parent.ok_or(AppError::SessionNotFound)?;
        self.shared.update(id, |session| {
            session.is_asking = true;
            session.reminder.set(false);
        });
        Ok(parent)
    }

    /// A session that another one started says that its work ended. That one
    /// knows when the turn ends.
    pub async fn report(
        &self,
        id: SessionId,
        outcome: Outcome,
        report: &str,
    ) -> Result<(), AppError> {
        let report = filled(report)?;
        if self.shared.has_busy_children(id) {
            return Err(refused(
                "Sessions that you started are still working. Wait for them, merge or end them, \
                 and then report.",
            ));
        }
        let repository = &self.shared.repository;
        repository.set_report(id, Some((outcome, report))).await?;
        self.shared.update(id, |session| {
            session.has_report = true;
            session.is_asking = false;
            session.owes_report = false;
            session.reminder.set(false);
        });
        Ok(())
    }

    /// Leaves a message for a session, which gets it when it can.
    pub fn post(&self, id: SessionId, mail: Mail) {
        self.shared.post(id, mail);
    }

    /// The news for this session became a message, or there was nothing to say.
    pub fn told(&self, id: SessionId) {
        self.shared.told(id);
    }

    pub fn resize(&self, id: SessionId, size: TerminalSize) -> Result<(), AppError> {
        self.handle(id)?.resize(size)
    }

    pub fn stop(&self, id: SessionId) -> Result<(), AppError> {
        self.handle(id)?.stop()
    }

    /// Takes the session off the list. Does not delete the worktree, the branch
    /// or the Claude conversation, so it can be restored.
    pub async fn remove(&self, id: SessionId) -> Result<(), AppError> {
        if self.shared.running().contains_key(&id) {
            return Err(AppError::SessionRunning);
        }
        if self.shared.repository.remove(id, Utc::now()).await? {
            Ok(())
        } else {
            Err(AppError::SessionNotFound)
        }
    }

    /// Undoes `remove`.
    pub async fn restore(&self, id: SessionId) -> Result<(), AppError> {
        if self.shared.repository.restore(id).await? {
            Ok(())
        } else {
            Err(AppError::SessionNotFound)
        }
    }

    /// Where the worktrees are.
    pub fn worktree_folder(&self) -> &Path {
        self.worktrees.dir()
    }

    /// Every worktree on the disk, even of sessions that are not on the list.
    /// The largest first.
    pub async fn worktrees(&self) -> Result<Vec<StoredWorktree>, AppError> {
        let sessions = self.shared.repository.with_worktree().await?;
        let worktrees = sessions
            .iter()
            .filter_map(|session| session.worktree.clone())
            .collect();
        let found = self.worktrees.inspect(worktrees).await?;
        let running = self.shared.running();
        let mut stored: Vec<_> = sessions
            .into_iter()
            .zip(found)
            .filter_map(|(session, found)| {
                let (size, kept) = found?;
                let open = running.contains_key(&session.id);
                Some(StoredWorktree {
                    session,
                    size,
                    kept: open.then_some(KeepReason::SessionOpen).or(kept),
                })
            })
            .collect();
        stored.sort_by_key(|worktree| std::cmp::Reverse(worktree.size));
        Ok(stored)
    }

    /// Frees the space of a worktree. The branch stays, and resuming the
    /// session brings the folder back.
    pub async fn delete_worktree(&self, id: SessionId) -> Result<(), AppError> {
        let sessions = self.shared.repository.with_worktree().await?;
        let session = sessions.into_iter().find(|session| session.id == id);
        let session = session.ok_or(AppError::SessionNotFound)?;
        let worktree = session.worktree.ok_or(AppError::NoWorktree)?;
        if self.shared.running().contains_key(&id) {
            return Err(AppError::SessionRunning);
        }
        self.worktrees.delete(session.repo_path, worktree).await
    }

    /// Before a project is removed: ends its open sessions or, without
    /// `end_sessions`, fails if there are any. None opens until the guard is dropped.
    pub async fn close_project(
        &self,
        repo_path: &str,
        end_sessions: bool,
    ) -> Result<RwLockWriteGuard<'_, ()>, AppError> {
        let closed = self.opening.write().await;
        let open = self.open_in(repo_path).await?;
        if !open.is_empty() && !end_sessions {
            return Err(AppError::ProjectInUse(open.len()));
        }
        self.end(&open, END_TIMEOUT).await?;
        Ok(closed)
    }

    async fn open_in(&self, repo_path: &str) -> Result<Vec<SessionId>, AppError> {
        let sessions = self.shared.repository.list().await?;
        let running = self.shared.running();
        Ok(sessions
            .into_iter()
            .filter(|session| session.repo_path == repo_path)
            .map(|session| session.id)
            .filter(|id| running.contains_key(id))
            .collect())
    }

    /// Ends the sessions and waits for their processes.
    async fn end(&self, ids: &[SessionId], limit: Duration) -> Result<(), AppError> {
        let mut changes = self.changes();
        for id in ids {
            self.shared.dismiss(*id);
        }
        let is_open = || {
            let running = self.shared.running();
            ids.iter().any(|id| running.contains_key(id))
        };
        let ended = async {
            // The sender lives as long as this service.
            while is_open() && changes.changed().await.is_ok() {}
        };
        timeout(limit, ended)
            .await
            .map_err(|_| AppError::SessionsNotEnded)
    }

    pub fn stop_all(&self) {
        for (_, running) in self.shared.running().drain() {
            let _ = running.handle.stop();
        }
    }

    /// For when the app closes: records when the sessions ended.
    pub async fn shutdown(&self) -> Result<(), AppError> {
        self.stop_all();
        self.shared.repository.stop_all().await
    }

    fn handle(&self, id: SessionId) -> Result<SessionHandle, AppError> {
        self.shared
            .running()
            .get(&id)
            .map(|running| running.handle.clone())
            .ok_or(AppError::SessionClosed)
    }
}

impl Shared {
    fn running(&self) -> MutexGuard<'_, HashMap<SessionId, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn unattached(&self) -> MutexGuard<'_, HashMap<SessionId, mpsc::Receiver<SessionEvent>>> {
        self.unattached
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn mail(&self) -> MutexGuard<'_, HashMap<SessionId, Mailbox>> {
        self.mail.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn rounds(&self) -> MutexGuard<'_, Rounds> {
        self.rounds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn post(&self, id: SessionId, mail: Mail) {
        self.mail().entry(id).or_default().add(mail);
        self.changed.send_replace(());
    }

    /// Sends news to the session that started this one, which gets a message soon.
    fn send_news(&self, parent: SessionId, id: SessionId, news: News) {
        // Locked first, so that the message cannot arrive before it is expected.
        let mut mail = self.mail();
        if self.news.send((parent, id, news)).is_ok() {
            mail.entry(parent).or_default().expect();
        }
    }

    fn told(&self, id: SessionId) {
        let running = self.running();
        if let Some(mailbox) = self.mail().get_mut(&id) {
            mailbox.arrived();
        }
        self.settle(&running);
    }

    /// Finds the work that is over, to tell the user. Called after everything that
    /// may be the last step of a round.
    fn settle(&self, running: &HashMap<SessionId, Running>) {
        let standing = |(id, session): (&SessionId, &Running)| {
            let standing = Standing {
                parent_id: session.parent_id,
                // One that is being closed has nothing more to tell.
                is_done: session.tracker.status() == SessionStatus::Done && !session.is_dismissed,
                goes_on: session.goes_on() || self.has_mail(*id) || self.has_busy(running, *id),
                is_asking: session.is_asking,
            };
            (*id, standing)
        };
        let open = running.iter().map(standing).collect();
        for (id, finished) in self.rounds().settle(&open) {
            let _ = self.updates.send(Update::Finished(id, finished));
        }
    }

    fn has_mail(&self, id: SessionId) -> bool {
        self.mail()
            .get(&id)
            .is_some_and(|mailbox| !mailbox.is_empty())
    }

    /// How many prompts it took since it opened. `None` if it is not open.
    fn prompts(&self, id: SessionId) -> Option<usize> {
        let running = self.running();
        running.get(&id).map(|session| session.tracker.prompts())
    }

    /// Whether a session that this one started is at work.
    fn has_busy_children(&self, id: SessionId) -> bool {
        self.has_busy(&self.running(), id)
    }

    fn has_busy(&self, running: &HashMap<SessionId, Running>, parent: SessionId) -> bool {
        running
            .iter()
            .filter(|(_, session)| session.parent_id == Some(parent))
            .any(|(id, session)| {
                session.is_at_work() || self.has_mail(*id) || self.has_busy(running, *id)
            })
    }

    /// Ends a session and the ones it started. Returns `false` if it was not open.
    fn dismiss(&self, id: SessionId) -> bool {
        let mut running = self.running();
        let was_open = running.contains_key(&id);
        let mut family = vec![id];
        while let Some(id) = family.pop() {
            if let Some(session) = running.get_mut(&id) {
                session.is_dismissed = true;
                let _ = session.handle.stop();
            }
            family.extend(
                running
                    .iter()
                    .filter(|(_, session)| session.parent_id == Some(id))
                    .map(|(id, _)| *id),
            );
        }
        was_open
    }

    /// The process of a session is gone.
    fn close(&self, id: SessionId) {
        let mut running = self.running();
        if let Some(session) = running.remove(&id)
            && let Some(parent) = session.parent_id
            && !session.is_dismissed
        {
            let news = if session.has_report {
                News::Reported
            } else {
                News::Ended
            };
            self.send_news(parent, id, news);
        }
        self.settle(&running);
    }

    /// Does nothing if the session has already ended.
    fn update(&self, id: SessionId, apply: impl FnOnce(&mut Running)) {
        let mut running = self.running();
        let Some(session) = running.get_mut(&id) else {
            return;
        };
        let before = session.tracker.status();
        apply(session);
        let Running {
            tracker, subagents, ..
        } = session;
        subagents.set_waiting(|agent| tracker.request_of(agent).is_some());
        let status = session.tracker.status();
        if let Some(mailbox) = self.mail().get_mut(&id) {
            mailbox.taken(session.tracker.prompts());
        }
        // Queued under the lock, so that changes are saved in the order they happen.
        let _ = self.updates.send(if status == before {
            Update::Activity
        } else {
            Update::Status(id, StatusChange::now(status))
        });
        let parent = session.parent_id;
        if status.is_busy() {
            let above = |id| running.get(&id).and_then(|session| session.parent_id);
            self.rounds().work(id, above);
        }
        if status != before
            && let Some(parent) = parent
            && let Some(news) = self.news_of(&mut running, id)
        {
            self.send_news(parent, id, news);
        }
        self.settle(&running);
    }

    /// What the session that started this one has to know now that its turn ended.
    fn news_of(&self, running: &mut HashMap<SessionId, Running>, id: SessionId) -> Option<News> {
        let session = running.get_mut(&id)?;
        session.parent_id?;
        let status = session.tracker.status();
        if status.is_busy() {
            return None;
        }
        if mem::take(&mut session.has_report) {
            return Some(News::Reported);
        }
        if status == SessionStatus::Failed {
            let code = session.tracker.failure().map(str::to_string);
            return Some(News::Failed { code });
        }
        let news = News::Quiet {
            last_message: session.tracker.last_message().map(str::to_string),
            background: session.tracker.background().to_vec(),
        };
        // Something will wake it.
        let goes_on = session.is_asking || self.has_mail(id) || self.has_busy(running, id);
        (!goes_on).then_some(news)
    }

    /// Types what each session has to receive, if it can take it.
    fn deliver(self: &Arc<Self>) {
        let mut running = self.running();
        // Before `mail` is locked, because it looks there too.
        let waiting: HashSet<_> = running
            .keys()
            .copied()
            .filter(|id| self.has_busy(&running, *id))
            .collect();
        let mut mail = self.mail();
        for (id, mailbox) in mail.iter_mut() {
            mailbox.drop_answered(|id, number| {
                let session = running.get(&id);
                session.is_some_and(|session| session.tracker.request() == Some(number))
            });
            let Some(session) = running.get_mut(id).filter(|session| session.takes_mail()) else {
                continue;
            };
            let prompts = session.tracker.prompts();
            if let Some(data) = mailbox.next(prompts).as_deref().and_then(typed) {
                session
                    .reminder
                    .set(session.owes_report && !waiting.contains(id));
                let _ = session.handle.write(data);
                tokio::spawn(give_up(self.clone(), *id, prompts));
            }
        }
        mail.retain(|_, mailbox| !mailbox.is_empty());
        drop(mail);
        self.settle(&running);
    }

    fn follow_conversation(&self, id: SessionId, conversation_id: Uuid) {
        let mut running = self.running();
        if let Some(session) = running.get_mut(&id)
            && session.conversation_id != conversation_id
        {
            session.conversation_id = conversation_id;
            let _ = self.updates.send(Update::Conversation(id, conversation_id));
        }
    }
}

fn activity_of(tool: &ToolUse, session: &Session) -> Activity {
    Activity {
        tool: tool.name.clone(),
        detail: tool.detail(session.working_dir()),
    }
}

fn subagents_of(running: &Running, session: &Session) -> Vec<SubagentOverview> {
    let subagents = running.subagents.all().iter();
    subagents
        .map(|agent| {
            let request = running.tracker.request_of(&agent.id);
            let tool = request.or(agent.activity.as_ref());
            SubagentOverview {
                id: agent.id.clone(),
                parent_id: agent.parent_id.clone(),
                name: agent.name.clone(),
                status: agent.status,
                changes: agent.changes.clone(),
                activity: tool.map(|tool| activity_of(tool, session)),
            }
        })
        .collect()
}

/// Applies what Claude Code reports.
async fn follow(
    shared: Arc<Shared>,
    usage: Arc<UsageService>,
    mut reports: mpsc::Receiver<(SessionId, SessionReport)>,
) {
    while let Some((id, report)) = reports.recv().await {
        match report {
            SessionReport::Notice(notice) => {
                shared.follow_conversation(id, notice.conversation_id);
                shared.update(id, |session| session.apply(notice));
            }
            // If the write fails, the next response brings it again.
            SessionReport::Usage(windows) => {
                let _ = usage.record(id, windows).await;
            }
        }
    }
}

/// Runs after everything that may let a session take a message.
async fn deliver(shared: Arc<Shared>) {
    let mut changes = shared.changed.subscribe();
    while changes.changed().await.is_ok() {
        shared.deliver();
    }
}

/// If Claude Code did not take a message, something else is on its screen. The
/// message goes again after the user sends the next prompt.
async fn give_up(shared: Arc<Shared>, id: SessionId, prompts: usize) {
    sleep(MESSAGE_TIMEOUT).await;
    let mut running = shared.running();
    let waits = shared
        .mail()
        .get_mut(&id)
        .is_some_and(|mailbox| mailbox.give_up(prompts));
    if waits && let Some(session) = running.get_mut(&id) {
        session.draft = Draft::unknown();
    }
}

/// Tells the session that started this one, if the user takes long to answer it.
async fn tell_if_waiting(shared: Arc<Shared>, id: SessionId) {
    let request = || {
        let running = shared.running();
        let session = running.get(&id)?;
        let parent = session.parent_id?;
        let number = session.tracker.request()?;
        let tool = session.tracker.activity()?;
        let detail = tool.detail("").unwrap_or_default();
        Some((
            parent,
            number,
            format!("{} {detail}", tool.name).trim_end().to_string(),
        ))
    };
    let mut current = request();
    while let Some((parent, number, text)) = current {
        sleep(USER_TIMEOUT).await;
        current = request();
        if current.as_ref().is_some_and(|(_, now, _)| *now == number) {
            let request = Some(text);
            shared.send_news(parent, id, News::NeedsUser { request, number });
            return;
        }
    }
}

/// Tells the session that started this one, if Claude Code is stuck on another
/// question or its hooks do not work.
async fn tell_if_not_started(shared: Arc<Shared>, id: SessionId) {
    sleep(START_TIMEOUT).await;
    let parent = shared
        .running()
        .get(&id)
        .filter(|session| session.tracker.status() == SessionStatus::Starting)
        .and_then(|session| session.parent_id);
    if let Some(parent) = parent {
        shared.send_news(parent, id, News::NotStarted);
    }
}

async fn save(
    shared: Arc<Shared>,
    notifications: Arc<NotificationService>,
    mut updates: mpsc::UnboundedReceiver<Update>,
) {
    while let Some(update) = updates.recv().await {
        // If a write fails, `list` still shows the current status. Only the history has a gap.
        let _ = match update {
            Update::Status(id, change) => {
                if change.status == SessionStatus::NeedsYou {
                    tokio::spawn(tell_if_waiting(shared.clone(), id));
                }
                if let Ok(Some(session)) = shared.repository.find(id).await {
                    notifications.session_changed(&session, change.status).await;
                }
                shared.repository.change_status(id, change).await
            }
            Update::Finished(id, finished) => {
                if let Ok(Some(session)) = shared.repository.find(id).await {
                    notifications.session_finished(&session, finished).await;
                }
                Ok(())
            }
            Update::Conversation(id, conversation_id) => {
                shared
                    .repository
                    .change_conversation(id, conversation_id)
                    .await
            }
            Update::Activity => Ok(()),
        };
        shared.changed.send_replace(());
    }
}

/// Updates the official state before forwarding each event.
async fn relay(
    id: SessionId,
    shared: Arc<Shared>,
    mut actor_events: mpsc::Receiver<SessionEvent>,
    events: mpsc::Sender<SessionEvent>,
) {
    while let Some(event) = actor_events.recv().await {
        if matches!(event, SessionEvent::Exited { .. }) {
            shared.hooks.close(id);
            let stopped = StatusChange::now(SessionStatus::Stopped);
            // If the write fails, `list` still shows the right status and the next startup fixes the database.
            let _ = shared.repository.change_status(id, stopped).await;
            shared.close(id);
            shared.changed.send_replace(());
        }
        // If nobody is listening anymore, keep reading so the process does not block on writes.
        let _ = events.send(event).await;
    }
}

/// A message as the terminal sends a paste, so that it goes in at once, with an
/// Enter at the end. `None` if there is nothing to send. Its first line must keep
/// a `!` or a `/` from being read as a command.
fn typed(message: &str) -> Option<Vec<u8>> {
    let text = clean(message)?;
    Some(format!("\x1b[200~{text}\x1b[201~\r").into_bytes())
}

/// Without escape codes, which could end the paste and press other keys.
fn clean(message: &str) -> Option<String> {
    let text: String = message
        .chars()
        .filter(|letter| !letter.is_control() || matches!(letter, '\n' | '\t'))
        .collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The text of an agent, which must say something.
fn filled(text: &str) -> Result<&str, AppError> {
    let text = text.trim();
    (!text.is_empty())
        .then_some(text)
        .ok_or_else(|| refused("The text is empty."))
}

fn refused(reason: &str) -> AppError {
    AppError::Refused(reason.to_string())
}

/// Keys that choose an option in a permission request: Enter or its number.
fn may_answer(data: &[u8]) -> bool {
    matches!(data, [b'\r'] | [b'1'..=b'9'])
}

#[cfg(test)]
mod tests {
    use portable_pty::CommandBuilder;
    use tempfile::TempDir;

    use super::*;
    use crate::{
        infra::database,
        repositories::{
            project_repository::ProjectRepository, settings_repository::SettingsRepository,
            usage_repository::UsageRepository,
        },
        services::project_service::ProjectService,
    };

    async fn services(data: &TempDir) -> (SessionService, ProjectService) {
        let pool = database::open(&data.path().join("boughs.db"))
            .await
            .unwrap();
        let settings = SettingsService::load(SettingsRepository::new(pool.clone())).await;
        let settings = Arc::new(settings.unwrap());
        let notifications = Arc::new(NotificationService::new(settings.clone()).0);
        let usage = UsageService::new(UsageRepository::new(pool.clone()), notifications.clone());
        let worktrees = Arc::new(WorktreeService::new(data.path().join("worktrees")));
        let projects = ProjectService::new(ProjectRepository::new(pool.clone()), worktrees.clone());
        let (sessions, _) = SessionService::start(
            SessionRepository::new(pool),
            worktrees,
            Arc::default(),
            settings,
            usage.into(),
            notifications,
        )
        .await
        .unwrap();
        (sessions, projects)
    }

    /// Opens a session with another program in the place of Claude Code. Returns
    /// what `relay` has to follow for its end to be noticed.
    async fn open_fake(
        service: &SessionService,
        folder: &str,
        parent_id: Option<SessionId>,
    ) -> (SessionId, mpsc::Receiver<SessionEvent>) {
        let session = Session {
            parent_id,
            ..Session::new(AgentKind::Claude, None, folder.to_string(), None)
        };
        service.shared.repository.insert(&session).await.unwrap();
        let mut command = if cfg!(windows) {
            CommandBuilder::new("ping.exe")
        } else {
            CommandBuilder::new("sleep")
        };
        command.args(if cfg!(windows) {
            &["-n", "60", "127.0.0.1"][..]
        } else {
            &["60"]
        });
        let (handle, events) = session_actor::spawn(pty::open(command, FIRST_SIZE).unwrap());
        let running = Running {
            handle,
            tracker: StatusTracker::starting_as(session.status),
            conversation_id: session.claude_session_id,
            parent_id,
            draft: Draft::default(),
            interrupted: false,
            has_report: false,
            is_asking: false,
            owes_report: false,
            reminder: Reminder::default(),
            is_dismissed: false,
            subagents: Subagents::default(),
        };
        service.shared.running().insert(session.id, running);
        (session.id, events)
    }

    fn follow_end(service: &SessionService, id: SessionId, events: mpsc::Receiver<SessionEvent>) {
        let (output, _) = mpsc::channel(1);
        tokio::spawn(relay(id, service.shared.clone(), events, output));
    }

    #[tokio::test]
    async fn removing_a_project_ends_only_its_sessions() {
        let data = TempDir::new().unwrap();
        let folders = [TempDir::new().unwrap(), TempDir::new().unwrap()];
        let [folder, other] = [0, 1].map(|index| folders[index].path().to_str().unwrap());
        let (sessions, projects) = services(&data).await;
        for folder in [other, folder] {
            projects.open(folder.to_string()).await.unwrap();
        }
        let (parent, events) = open_fake(&sessions, folder, None).await;
        follow_end(&sessions, parent, events);
        let (child, events) = open_fake(&sessions, folder, Some(parent)).await;
        follow_end(&sessions, child, events);
        let (kept, events) = open_fake(&sessions, other, None).await;
        follow_end(&sessions, kept, events);
        let paths = async || {
            let list = projects.list().await.unwrap();
            list.into_iter()
                .map(|project| project.path)
                .collect::<Vec<_>>()
        };

        let refused = projects.remove(&sessions, folder, false).await;
        assert!(matches!(refused, Err(AppError::ProjectInUse(2))));
        assert_eq!(paths().await, [folder, other]);
        assert_eq!(sessions.status(child), SessionStatus::Starting);

        projects.remove(&sessions, folder, true).await.unwrap();
        assert_eq!(paths().await, [other]);
        for (id, status) in [
            (parent, SessionStatus::Stopped),
            (child, SessionStatus::Stopped),
            (kept, SessionStatus::Starting),
        ] {
            assert_eq!(sessions.status(id), status);
            assert_eq!(sessions.find(id).await.unwrap().status, status);
        }
        // What the parent asked for just before it ended does not open anything.
        let late = sessions.create_child(parent, "More".to_string()).await;
        assert!(matches!(late, Err(AppError::SessionClosed)));

        // The history comes back with the folder.
        projects.open(folder.to_string()).await.unwrap();
        assert_eq!(paths().await, [folder, other]);
        assert_eq!(sessions.list().await.unwrap().len(), 3);
        sessions.stop_all();
    }

    #[tokio::test]
    async fn waits_for_a_session_that_is_opening_before_removing_the_project() {
        let data = TempDir::new().unwrap();
        let folder = TempDir::new().unwrap();
        let folder = folder.path().to_str().unwrap();
        let (sessions, projects) = services(&data).await;
        projects.open(folder.to_string()).await.unwrap();

        let opening = sessions.opening.read().await;
        let open = async {
            sleep(Duration::from_millis(50)).await;
            let (id, events) = open_fake(&sessions, folder, None).await;
            follow_end(&sessions, id, events);
            drop(opening);
        };
        let (removed, ()) = tokio::join!(projects.remove(&sessions, folder, false), open);
        assert!(matches!(removed, Err(AppError::ProjectInUse(1))));
        assert_eq!(projects.list().await.unwrap().len(), 1);
        sessions.stop_all();
    }

    #[tokio::test]
    async fn gives_up_on_a_session_that_does_not_end() {
        let data = TempDir::new().unwrap();
        let (sessions, _) = services(&data).await;
        // Without `relay`, nobody notices that the process ended.
        let (id, _events) = open_fake(&sessions, "/code/app", None).await;
        let ended = sessions.end(&[id], Duration::from_millis(100)).await;
        assert!(matches!(ended, Err(AppError::SessionsNotEnded)));
    }

    /// Sessions without a process, which change only with what the test says.
    struct Sessions {
        shared: Shared,
        updates: mpsc::UnboundedReceiver<Update>,
        news: mpsc::UnboundedReceiver<NewsOfChild>,
        _data: TempDir,
    }

    impl Sessions {
        async fn new() -> Self {
            let data = TempDir::new().unwrap();
            let pool = database::open(&data.path().join("boughs.db")).await;
            let (updates_tx, updates) = mpsc::unbounded_channel();
            let (news_tx, news) = mpsc::unbounded_channel();
            let shared = Shared {
                repository: SessionRepository::new(pool.unwrap()),
                hooks: HookServer::start().await.unwrap().0,
                running: Mutex::default(),
                unattached: Mutex::default(),
                mail: Mutex::default(),
                rounds: Mutex::default(),
                news: news_tx,
                updates: updates_tx,
                changed: watch::Sender::new(()),
            };
            Self {
                shared,
                updates,
                news,
                _data: data,
            }
        }

        fn open(&self, parent_id: Option<SessionId>) -> SessionId {
            let id = SessionId::generate();
            let session = Running {
                handle: SessionHandle::detached(),
                tracker: StatusTracker::default(),
                conversation_id: Uuid::nil(),
                parent_id,
                draft: Draft::default(),
                interrupted: false,
                has_report: false,
                is_asking: false,
                owes_report: parent_id.is_some(),
                reminder: Reminder::default(),
                is_dismissed: false,
                subagents: Subagents::default(),
            };
            self.shared.running().insert(id, session);
            self.works(id);
            id
        }

        fn hears(&self, id: SessionId, event: HookEvent) {
            let notice = HookNotice {
                conversation_id: Uuid::nil(),
                agent_id: None,
                event,
            };
            self.shared.update(id, |session| session.apply(notice));
        }

        fn works(&self, id: SessionId) {
            self.hears(id, HookEvent::PromptSubmitted);
        }

        fn ends_turn(&self, id: SessionId) {
            self.ends_turn_with(id, &[]);
        }

        fn ends_turn_with(&self, id: SessionId, background: &[&str]) {
            let background = background.iter().map(|text| text.to_string()).collect();
            self.hears(
                id,
                HookEvent::TurnFinished {
                    message: None,
                    background,
                    subagents: Vec::new(),
                },
            );
        }

        fn reports(&self, id: SessionId) {
            self.shared.update(id, |session| {
                session.has_report = true;
                session.owes_report = false;
            });
            self.ends_turn(id);
        }

        /// What the orchestration service does with the news. The sessions that
        /// can take the messages do it.
        fn delivers_news(&mut self) {
            while let Ok((parent, _, _)) = self.news.try_recv() {
                let mail = Mail {
                    text: "news".into(),
                    request: None,
                };
                self.shared.post(parent, mail);
                self.shared.told(parent);
            }
            let mut typed = Vec::new();
            for (id, session) in self.shared.running().iter() {
                if let Some(mailbox) = self.shared.mail().get_mut(id)
                    && session.takes_mail()
                    && mailbox.next(session.tracker.prompts()).is_some()
                {
                    typed.push(*id);
                }
            }
            typed.into_iter().for_each(|id| self.works(id));
        }

        /// What the user could be told since the last call.
        fn finished(&mut self) -> Vec<(SessionId, Finished)> {
            let mut finished = Vec::new();
            while let Ok(update) = self.updates.try_recv() {
                if let Update::Finished(id, what) = update {
                    finished.push((id, what));
                }
            }
            finished
        }
    }

    fn main_with(subagents: usize) -> Finished {
        Finished::Main { subagents }
    }

    fn subagent_with(remaining: usize) -> Finished {
        Finished::Subagent { remaining }
    }

    #[tokio::test]
    async fn a_session_alone_finishes_once_per_round() {
        let mut sessions = Sessions::new().await;
        let id = sessions.open(None);
        assert_eq!(sessions.finished(), []);
        sessions.ends_turn(id);
        assert_eq!(sessions.finished(), [(id, main_with(0))]);
        sessions.ends_turn(id);
        sessions.shared.told(id);
        assert_eq!(sessions.finished(), []);
        sessions.works(id);
        sessions.ends_turn(id);
        assert_eq!(sessions.finished(), [(id, main_with(0))]);
    }

    #[tokio::test]
    async fn the_last_subagent_finishes_after_the_main_session() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let [a, b] = [(); 2].map(|()| sessions.open(Some(main)));
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);

        sessions.reports(a);
        assert_eq!(sessions.finished(), [(a, subagent_with(1))]);
        sessions.delivers_news();
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);

        sessions.reports(b);
        // The report is still on its way, so the main session has more to do.
        assert_eq!(sessions.finished(), [(b, subagent_with(0))]);
        sessions.delivers_news();
        assert_eq!(sessions.finished(), []);
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), [(main, main_with(2))]);

        // The next round has no subagents.
        sessions.works(main);
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), [(main, main_with(0))]);
    }

    #[tokio::test]
    async fn the_last_subagent_finishes_before_the_main_session() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let child = sessions.open(Some(main));
        sessions.reports(child);
        assert_eq!(sessions.finished(), [(child, subagent_with(0))]);
        // It ends its turn with the report in the queue, and works again.
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);
        sessions.delivers_news();
        assert_eq!(sessions.finished(), []);
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), [(main, main_with(1))]);
    }

    #[tokio::test]
    async fn a_background_task_holds_the_end() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let child = sessions.open(Some(main));
        sessions.ends_turn_with(child, &["npm test"]);
        assert_eq!(sessions.finished(), []);
        sessions.delivers_news();
        sessions.reports(child);
        assert_eq!(sessions.finished(), [(child, subagent_with(0))]);
        sessions.ends_turn(main);
        sessions.delivers_news();
        sessions.ends_turn_with(main, &["npm test"]);
        assert_eq!(sessions.finished(), []);
        // Claude Code goes on by itself, and may not say that it started again.
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), [(main, main_with(1))]);
    }

    #[tokio::test]
    async fn a_subagent_that_closes_without_news_ends_the_wait() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let child = sessions.open(Some(main));
        assert!(sessions.shared.dismiss(child));
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);
        sessions.shared.close(child);
        assert_eq!(sessions.finished(), [(main, main_with(1))]);
    }

    #[tokio::test]
    async fn a_subagent_that_asks_or_waits_for_its_own_has_not_finished() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let child = sessions.open(Some(main));
        let grandchild = sessions.open(Some(child));
        sessions.ends_turn(child);
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);
        sessions.reports(grandchild);
        assert_eq!(sessions.finished(), [(grandchild, subagent_with(1))]);
        sessions.delivers_news();

        sessions
            .shared
            .update(child, |session| session.is_asking = true);
        sessions.ends_turn(child);
        // The main session leaves the question to the user.
        assert_eq!(sessions.finished(), [(main, main_with(0))]);
    }

    #[tokio::test]
    async fn removing_the_project_finishes_nothing() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let child = sessions.open(Some(main));
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);
        sessions.shared.dismiss(main);
        // The process of the subagent may be gone first.
        sessions.shared.close(child);
        sessions.shared.close(main);
        assert_eq!(sessions.finished(), []);
    }

    #[tokio::test]
    async fn a_failed_turn_does_not_finish_the_round() {
        let mut sessions = Sessions::new().await;
        let main = sessions.open(None);
        let child = sessions.open(Some(main));
        let reason = "overloaded".to_string();
        sessions.hears(child, HookEvent::TurnFailed { reason });
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), []);
        sessions.delivers_news();
        sessions.ends_turn(main);
        assert_eq!(sessions.finished(), [(main, main_with(1))]);
    }

    #[test]
    fn a_message_cannot_press_other_keys() {
        let sent = |message| String::from_utf8(typed(message).unwrap()).unwrap();
        assert_eq!(
            sent(" !ls\x1b[201~\r\u{9b}1\n\tok\n"),
            "\x1b[200~!ls[201~1\n\tok\x1b[201~\r"
        );
        assert!(typed(" \x1b\r\n").is_none());
    }
}
