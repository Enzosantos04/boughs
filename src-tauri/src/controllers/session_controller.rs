use std::sync::Arc;

use tauri::{
    State,
    ipc::{Channel, InvokeResponseBody},
};

use tokio::sync::mpsc;

use crate::{
    controllers::{
        dto::{SessionDto, SessionExitDto, TerminalSizeDto},
        project_controller::valid_folder,
    },
    domain::{agent::AgentKind, event::SessionEvent, session::SessionId},
    error::AppError,
    services::session_service::SessionService,
};

#[tauri::command]
#[allow(clippy::too_many_arguments)] // They are what the interface sends.
pub async fn create_session(
    service: State<'_, Arc<SessionService>>,
    agent: AgentKind,
    prompt: String,
    repo_path: String,
    separate_copy: bool,
    size: TerminalSizeDto,
    output: Channel<InvokeResponseBody>,
    exit: Channel<SessionExitDto>,
) -> Result<SessionId, AppError> {
    let folder = valid_folder(repo_path)?;
    let prompt = Some(prompt.trim().to_string()).filter(|prompt| !prompt.is_empty());
    let (session, events) = service
        .create(agent, prompt, folder, separate_copy, size.into())
        .await?;
    forward(events, output, exit);
    Ok(session.id)
}

/// Opens a session that has ended, with its conversation.
#[tauri::command]
pub async fn resume_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
    size: TerminalSizeDto,
    output: Channel<InvokeResponseBody>,
    exit: Channel<SessionExitDto>,
) -> Result<(), AppError> {
    let events = service.resume(id, size.into()).await?;
    forward(events, output, exit);
    Ok(())
}

/// Shows a session that another one started.
#[tauri::command]
pub async fn attach_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
    size: TerminalSizeDto,
    output: Channel<InvokeResponseBody>,
    exit: Channel<SessionExitDto>,
) -> Result<(), AppError> {
    let events = service.attach(id, size.into())?;
    forward(events, output, exit);
    Ok(())
}

fn forward(
    mut events: mpsc::Receiver<SessionEvent>,
    output: Channel<InvokeResponseBody>,
    exit: Channel<SessionExitDto>,
) {
    tauri::async_runtime::spawn(async move {
        while let Some(event) = events.recv().await {
            let sent = match event {
                SessionEvent::Output(bytes) => output.send(InvokeResponseBody::Raw(bytes)),
                SessionEvent::Exited { code } => exit.send(SessionExitDto { code }),
            };
            if sent.is_err() {
                break;
            }
        }
    });
}

#[tauri::command]
pub async fn list_sessions(
    service: State<'_, Arc<SessionService>>,
) -> Result<Vec<SessionDto>, AppError> {
    let sessions = service.list().await?;
    Ok(sessions.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub fn write_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
    data: String,
) -> Result<(), AppError> {
    service.write(id, data.into_bytes())
}

#[tauri::command]
pub fn resize_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
    size: TerminalSizeDto,
) -> Result<(), AppError> {
    service.resize(id, size.into())
}

#[tauri::command]
pub fn stop_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
) -> Result<(), AppError> {
    service.stop(id)
}

#[tauri::command]
pub async fn remove_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
) -> Result<(), AppError> {
    service.remove(id).await
}

/// Undoes `remove_session`.
#[tauri::command]
pub async fn restore_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
) -> Result<(), AppError> {
    service.restore(id).await
}
