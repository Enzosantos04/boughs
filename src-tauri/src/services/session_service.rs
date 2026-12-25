use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::{OnceCell, mpsc};

use crate::{
    domain::{
        agent::AgentKind,
        event::SessionEvent,
        session::{Session, SessionId, SessionStatus, TerminalSize},
    },
    error::AppError,
    infra::{
        claude,
        executables::{self, ClaudeExecutable},
        pty,
        session_actor::{self, SessionHandle},
    },
};

const EVENT_QUEUE: usize = 64;

struct Entry {
    session: Session,
    handle: SessionHandle,
}

type Sessions = Arc<Mutex<HashMap<SessionId, Entry>>>;

/// O mutex protege só o mapa e nunca fica preso durante um `await`.
#[derive(Default)]
pub struct SessionService {
    sessions: Sessions,
    claude: OnceCell<ClaudeExecutable>,
}

impl SessionService {
    pub async fn create(
        &self,
        agent: AgentKind,
        cwd: PathBuf,
        size: TerminalSize,
    ) -> Result<(Session, mpsc::Receiver<SessionEvent>), AppError> {
        if !agent.is_supported() {
            return Err(AppError::AgentUnavailable(agent.name()));
        }
        // Só o sucesso fica guardado: depois de um erro, dá para instalar e tentar de novo.
        let claude = self
            .claude
            .get_or_try_init(|| blocking(executables::find_claude))
            .await?;
        let command = claude::command(claude, &cwd);
        let process = blocking(move || pty::open(command, size)).await?;
        let (handle, actor_events) = session_actor::spawn(process);

        let session = Session {
            id: SessionId::generate(),
            agent,
            cwd,
            status: SessionStatus::Starting,
        };
        lock(&self.sessions).insert(
            session.id,
            Entry {
                session: session.clone(),
                handle,
            },
        );

        let (events_tx, events_rx) = mpsc::channel(EVENT_QUEUE);
        tokio::spawn(relay(
            self.sessions.clone(),
            session.id,
            actor_events,
            events_tx,
        ));
        Ok((session, events_rx))
    }

    pub fn list(&self) -> Vec<Session> {
        lock(&self.sessions)
            .values()
            .map(|entry| entry.session.clone())
            .collect()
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

    /// Encerra e esquece todas as sessões.
    pub fn stop_all(&self) {
        for (_, entry) in lock(&self.sessions).drain() {
            let _ = entry.handle.stop();
        }
    }

    fn handle(&self, id: SessionId) -> Result<SessionHandle, AppError> {
        lock(&self.sessions)
            .get(&id)
            .map(|entry| entry.handle.clone())
            .ok_or(AppError::SessionNotFound)
    }
}

/// Atualiza o estado oficial antes de repassar cada evento.
async fn relay(
    sessions: Sessions,
    id: SessionId,
    mut actor_events: mpsc::Receiver<SessionEvent>,
    events: mpsc::Sender<SessionEvent>,
) {
    while let Some(event) = actor_events.recv().await {
        if matches!(event, SessionEvent::Exited { .. })
            && let Some(entry) = lock(&sessions).get_mut(&id)
        {
            entry.session.status = SessionStatus::Stopped;
        }
        // Se ninguém escuta mais, segue lendo para o processo não travar na escrita.
        let _ = events.send(event).await;
    }
}

fn lock(sessions: &Sessions) -> MutexGuard<'_, HashMap<SessionId, Entry>> {
    sessions.lock().unwrap_or_else(PoisonError::into_inner)
}

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}
