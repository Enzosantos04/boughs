use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::Utc;
use tokio::sync::{mpsc, watch};
use uuid::Uuid;

use crate::{
    domain::{
        agent::AgentKind,
        diff::{Diff, FileDiff},
        event::SessionEvent,
        hook::SessionReport,
        session::{
            Activity, Session, SessionId, SessionOverview, SessionStatus, StatusChange,
            TerminalSize,
        },
        status_tracker::StatusTracker,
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
        blocking, claude_service::ClaudeService, notification_service::NotificationService,
        usage_service::UsageService, worktree_service::WorktreeService,
    },
};

const EVENT_QUEUE: usize = 64;

/// A session with a live process. The rest exist only in the database.
struct Running {
    handle: SessionHandle,
    tracker: StatusTracker,
    conversation_id: Uuid,
}

/// Something to save, in the order it happened.
enum Update {
    Status(SessionId, StatusChange),
    Conversation(SessionId, Uuid),
    /// Lives only in memory, but the interface shows it.
    Activity,
}

/// What the service shares with its background tasks. The mutex guards only
/// the map and is never held across an `await`.
struct Shared {
    repository: SessionRepository,
    hooks: HookServer,
    running: Mutex<HashMap<SessionId, Running>>,
    updates: mpsc::UnboundedSender<Update>,
    changed: watch::Sender<()>,
}

pub struct SessionService {
    shared: Arc<Shared>,
    worktrees: Arc<WorktreeService>,
    claude: Arc<ClaudeService>,
}

impl SessionService {
    /// Also fixes sessions that were still open if the app did not close properly.
    pub async fn start(
        repository: SessionRepository,
        worktrees: Arc<WorktreeService>,
        claude: Arc<ClaudeService>,
        usage: Arc<UsageService>,
        notifications: Arc<NotificationService>,
    ) -> Result<Self, AppError> {
        repository.stop_all().await?;
        let (hooks, reports) = HookServer::start().await?;
        let (updates_tx, updates_rx) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            repository,
            hooks,
            running: Mutex::default(),
            updates: updates_tx,
            changed: watch::Sender::new(()),
        });
        tokio::spawn(follow(shared.clone(), usage, reports));
        tokio::spawn(save(shared.clone(), notifications, updates_rx));
        Ok(Self {
            shared,
            worktrees,
            claude,
        })
    }

    /// Notified whenever `list` has something new.
    pub fn changes(&self) -> watch::Receiver<()> {
        self.shared.changed.subscribe()
    }

    pub async fn create(
        &self,
        agent: AgentKind,
        prompt: Option<String>,
        folder: String,
        size: TerminalSize,
    ) -> Result<(Session, mpsc::Receiver<SessionEvent>), AppError> {
        if !agent.is_supported() {
            return Err(AppError::AgentUnavailable(agent.name()));
        }

        // Before the worktree, so a missing Claude leaves nothing to undo.
        let claude = self.claude.executable().await?;
        let (repo_path, worktree) = self.worktrees.create(folder, prompt.as_deref()).await?;
        let session = Session::new(agent, prompt, repo_path.clone(), worktree.clone());
        if let Err(error) = self.shared.repository.insert(&session).await {
            let _ = self.worktrees.discard(repo_path, worktree).await;
            return Err(error);
        }
        match self.open(claude, &session, Conversation::New, size).await {
            Ok(events) => Ok((session, events)),
            Err(error) => {
                // The error that matters to the user is the one from opening.
                let _ = self.shared.repository.delete(session.id).await;
                let _ = self.worktrees.discard(repo_path, worktree).await;
                Err(error)
            }
        }
    }

    /// Opens a session that has ended, in the same folder and conversation.
    pub async fn resume(
        &self,
        id: SessionId,
        size: TerminalSize,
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
        let (conversation, status) = if has_conversation {
            (Conversation::Resumed, SessionStatus::Done)
        } else {
            (Conversation::New, SessionStatus::Starting)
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
        let hooks = self.shared.hooks.open(session.id);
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
                conversation_id: session.claude_session_id,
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

    /// Newest first.
    pub async fn list(&self) -> Result<Vec<SessionOverview>, AppError> {
        let sessions = self.shared.repository.list().await?;
        let mut changes = self.shared.repository.status_changes().await?;
        let running = self.shared.running();
        let overviews = sessions.into_iter().map(|mut session| {
            let tracker = running.get(&session.id).map(|running| &running.tracker);
            // No process means no open session, even if the database does not know yet.
            session.status = tracker.map_or(SessionStatus::Stopped, StatusTracker::status);
            let activity = tracker
                .and_then(StatusTracker::activity)
                .map(|tool| Activity {
                    tool: tool.name.clone(),
                    detail: tool.detail(session.working_dir()),
                });
            SessionOverview {
                changes: changes.remove(&session.id).unwrap_or_default(),
                activity,
                failure: tracker.and_then(StatusTracker::failure).map(str::to_string),
                session,
            }
        });
        Ok(overviews.collect())
    }

    pub async fn diff(&self, id: SessionId) -> Result<Diff, AppError> {
        let (_, worktree) = self.worktree(id).await?;
        self.worktrees.diff(worktree).await
    }

    pub async fn file_diff(
        &self,
        id: SessionId,
        path: String,
        old_path: Option<String>,
    ) -> Result<FileDiff, AppError> {
        let (_, worktree) = self.worktree(id).await?;
        self.worktrees.file_diff(worktree, path, old_path).await
    }

    /// Merges the session into its base branch and ends it. The branch and the
    /// folder stay, so it can be resumed. `message` is for the changes that are
    /// not in a commit yet.
    pub async fn merge(&self, id: SessionId, message: Option<String>) -> Result<(), AppError> {
        let (repo_path, worktree) = self.worktree(id).await?;
        let status = self
            .shared
            .running()
            .get(&id)
            .map(|running| running.tracker.status());
        if status.is_some_and(SessionStatus::is_busy) {
            return Err(AppError::AgentBusy);
        }
        self.worktrees.merge(repo_path, worktree, message).await?;
        self.shared.repository.mark_merged(id, Utc::now()).await?;
        if let Ok(handle) = self.handle(id) {
            let _ = handle.stop();
        }
        self.shared.changed.send_replace(());
        Ok(())
    }

    async fn find(&self, id: SessionId) -> Result<Session, AppError> {
        self.shared
            .repository
            .find(id)
            .await?
            .ok_or(AppError::SessionNotFound)
    }

    /// The repository and the worktree of a session.
    async fn worktree(&self, id: SessionId) -> Result<(String, Worktree), AppError> {
        let session = self.find(id).await?;
        let worktree = session.worktree.ok_or(AppError::NoWorktree)?;
        Ok((session.repo_path, worktree))
    }

    pub fn write(&self, id: SessionId, data: Vec<u8>) -> Result<(), AppError> {
        let answers = may_answer(&data);
        self.handle(id)?.write(data)?;
        if answers {
            self.shared.update(id, StatusTracker::answer);
        }
        Ok(())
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

    /// Does nothing if the session has already ended.
    fn update(&self, id: SessionId, apply: impl FnOnce(&mut StatusTracker)) {
        let mut running = self.running();
        let Some(Running { tracker, .. }) = running.get_mut(&id) else {
            return;
        };
        let before = tracker.status();
        apply(tracker);
        let status = tracker.status();
        // Queued under the lock, so that changes are saved in the order they happen.
        let _ = self.updates.send(if status == before {
            Update::Activity
        } else {
            Update::Status(id, StatusChange::now(status))
        });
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
                shared.update(id, |tracker| tracker.apply(notice));
            }
            // If the write fails, the next response brings it again.
            SessionReport::Usage(windows) => {
                let _ = usage.record(id, windows).await;
            }
        }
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
                if let Ok(Some(session)) = shared.repository.find(id).await {
                    notifications.session_changed(&session, change.status).await;
                }
                shared.repository.change_status(id, change).await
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
            shared.running().remove(&id);
            shared.changed.send_replace(());
        }
        // If nobody is listening anymore, keep reading so the process does not block on writes.
        let _ = events.send(event).await;
    }
}

/// Keys that choose an option in a permission request: Enter or its number.
fn may_answer(data: &[u8]) -> bool {
    matches!(data, [b'\r'] | [b'1'..=b'9'])
}
