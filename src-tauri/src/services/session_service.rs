use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::{OnceCell, mpsc};

use crate::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        project::Project,
        session::{Session, SessionId, SessionStatus, TerminalSize},
    },
    error::AppError,
    infra::{
        claude,
        executables::{self, ClaudeExecutable},
        pty::{self, PtyProcess},
        session_actor::{self, SessionHandle},
    },
    repositories::session_repository::SessionRepository,
    services::{blocking, worktree_service::WorktreeService},
};

const EVENT_QUEUE: usize = 64;

/// Sessions with a live process. The rest exist only in the database.
type Running = Arc<Mutex<HashMap<SessionId, SessionHandle>>>;

/// The mutex guards only the map and is never held across an `await`.
pub struct SessionService {
    repository: SessionRepository,
    worktrees: WorktreeService,
    running: Running,
    claude: OnceCell<ClaudeExecutable>,
}

impl SessionService {
    /// Also fixes sessions that were still open when the app closed.
    pub async fn start(
        repository: SessionRepository,
        worktrees: WorktreeService,
    ) -> Result<Self, AppError> {
        repository.stop_interrupted().await?;
        Ok(Self {
            repository,
            worktrees,
            running: Running::default(),
            claude: OnceCell::new(),
        })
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
                let _ = self.repository.delete(session.id).await;
                let _ = self.worktrees.discard(repo_path, worktree).await;
                return Err(error);
            }
        };

        let (handle, actor_events) = session_actor::spawn(process);
        lock(&self.running).insert(session.id, handle);
        let (events_tx, events_rx) = mpsc::channel(EVENT_QUEUE);
        tokio::spawn(relay(
            session.id,
            self.repository.clone(),
            self.running.clone(),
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
        self.repository.insert(session).await?;
        let command = claude::command(claude, session);
        blocking(move || pty::open(command, size)).await
    }

    pub async fn list(&self) -> Result<Vec<Session>, AppError> {
        let mut sessions = self.repository.list().await?;
        let running = lock(&self.running);
        for session in &mut sessions {
            // No process means no open session, even if the database does not know yet.
            if session.status == SessionStatus::Starting && !running.contains_key(&session.id) {
                session.status = SessionStatus::Stopped;
            }
        }
        Ok(sessions)
    }

    pub fn write(&self, id: SessionId, data: Vec<u8>) -> Result<(), AppError> {
        self.handle(id)?.write(data)
    }

    pub fn resize(&self, id: SessionId, size: TerminalSize) -> Result<(), AppError> {
        self.handle(id)?.resize(size)
    }

    pub fn stop(&self, id: SessionId) -> Result<(), AppError> {
        self.handle(id)?.stop()
    }

    /// Takes the session off the list. Does not delete the worktree, the branch or the Claude conversation.
    pub async fn remove(&self, id: SessionId) -> Result<(), AppError> {
        if lock(&self.running).contains_key(&id) {
            return Err(AppError::SessionRunning);
        }
        if self.repository.delete(id).await? {
            Ok(())
        } else {
            Err(AppError::SessionNotFound)
        }
    }

    pub fn stop_all(&self) {
        for (_, handle) in lock(&self.running).drain() {
            let _ = handle.stop();
        }
    }

    fn handle(&self, id: SessionId) -> Result<SessionHandle, AppError> {
        lock(&self.running)
            .get(&id)
            .cloned()
            .ok_or(AppError::SessionClosed)
    }
}

/// Updates the official state before forwarding each event.
async fn relay(
    id: SessionId,
    repository: SessionRepository,
    running: Running,
    mut actor_events: mpsc::Receiver<SessionEvent>,
    events: mpsc::Sender<SessionEvent>,
) {
    while let Some(event) = actor_events.recv().await {
        if matches!(event, SessionEvent::Exited { .. }) {
            // If the write fails, `list` still shows the right status and the next startup fixes the database.
            let _ = repository.update_status(id, SessionStatus::Stopped).await;
            lock(&running).remove(&id);
        }
        // If nobody is listening anymore, keep reading so the process does not block on writes.
        let _ = events.send(event).await;
    }
}

fn lock(running: &Running) -> MutexGuard<'_, HashMap<SessionId, SessionHandle>> {
    running.lock().unwrap_or_else(PoisonError::into_inner)
}
