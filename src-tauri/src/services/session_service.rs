use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use chrono::Utc;
use tokio::sync::{OnceCell, mpsc, watch};
use uuid::Uuid;

use crate::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        hook::HookNotice,
        project::Project,
        session::{
            Activity, Session, SessionId, SessionOverview, SessionStatus, StatusChange,
            TerminalSize,
        },
        status_tracker::StatusTracker,
    },
    error::AppError,
    infra::{
        claude,
        executables::{self, ClaudeExecutable},
        hook_server::HookServer,
        pty::{self, PtyProcess},
        session_actor::{self, SessionHandle},
    },
    repositories::session_repository::SessionRepository,
    services::{blocking, worktree_service::WorktreeService},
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
    worktrees: WorktreeService,
    claude: OnceCell<ClaudeExecutable>,
}

impl SessionService {
    /// Also fixes sessions that were still open if the app did not close properly.
    pub async fn start(
        repository: SessionRepository,
        worktrees: WorktreeService,
    ) -> Result<Self, AppError> {
        repository.stop_all().await?;
        let (hooks, notices) = HookServer::start().await?;
        let (updates_tx, updates_rx) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            repository,
            hooks,
            running: Mutex::default(),
            updates: updates_tx,
            changed: watch::Sender::new(()),
        });
        tokio::spawn(follow(shared.clone(), notices));
        tokio::spawn(save(shared.clone(), updates_rx));
        Ok(Self {
            shared,
            worktrees,
            claude: OnceCell::new(),
        })
    }

    /// Notified whenever `list` has something new.
    pub fn changes(&self) -> watch::Receiver<()> {
        self.shared.changed.subscribe()
    }

    pub async fn project(&self, folder: String) -> Result<Project, AppError> {
        self.worktrees.project(folder).await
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
        let claude = self.claude().await?;
        let (repo_path, worktree) = self.worktrees.create(folder, prompt.as_deref()).await?;
        let session = Session::new(agent, prompt, repo_path.clone(), worktree.clone());
        let process = match self.open(claude, &session, size).await {
            Ok(process) => process,
            Err(error) => {
                // The error that matters to the user is the one from opening.
                self.shared.hooks.close(session.id);
                let _ = self.shared.repository.delete(session.id).await;
                let _ = self.worktrees.discard(repo_path, worktree).await;
                return Err(error);
            }
        };

        let (handle, actor_events) = session_actor::spawn(process);
        self.shared.running().insert(
            session.id,
            Running {
                handle,
                tracker: StatusTracker::default(),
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
        Ok((session, events_rx))
    }

    async fn claude(&self) -> Result<&ClaudeExecutable, AppError> {
        // Only success is cached: after an error, the user can install it and try again.
        self.claude
            .get_or_try_init(|| blocking(executables::find_claude))
            .await
    }

    /// Saves the session and starts its process.
    async fn open(
        &self,
        claude: &ClaudeExecutable,
        session: &Session,
        size: TerminalSize,
    ) -> Result<PtyProcess, AppError> {
        self.shared.repository.insert(session).await?;
        let hooks = self.shared.hooks.open(session.id);
        let command = claude::command(claude, session, &hooks);
        blocking(move || pty::open(command, size)).await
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

    /// Takes the session off the list. Does not delete the worktree, the branch or the Claude conversation.
    pub async fn remove(&self, id: SessionId) -> Result<(), AppError> {
        if self.shared.running().contains_key(&id) {
            return Err(AppError::SessionRunning);
        }
        if self.shared.repository.delete(id).await? {
            Ok(())
        } else {
            Err(AppError::SessionNotFound)
        }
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
            let at = Utc::now();
            Update::Status(id, StatusChange { status, at })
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
async fn follow(shared: Arc<Shared>, mut notices: mpsc::Receiver<(SessionId, HookNotice)>) {
    while let Some((id, notice)) = notices.recv().await {
        shared.follow_conversation(id, notice.conversation_id);
        shared.update(id, |tracker| tracker.apply(notice));
    }
}

async fn save(shared: Arc<Shared>, mut updates: mpsc::UnboundedReceiver<Update>) {
    while let Some(update) = updates.recv().await {
        // If a write fails, `list` still shows the current status. Only the history has a gap.
        let _ = match update {
            Update::Status(id, change) => shared.repository.change_status(id, change).await,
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
            let stopped = StatusChange {
                status: SessionStatus::Stopped,
                at: Utc::now(),
            };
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
