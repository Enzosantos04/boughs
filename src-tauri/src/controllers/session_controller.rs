use std::path::PathBuf;

use tauri::{
    State,
    ipc::{Channel, InvokeResponseBody},
};

use crate::{
    controllers::dto::{SessionDto, SessionExitDto, TerminalSizeDto},
    domain::{agent::AgentKind, event::SessionEvent, session::SessionId},
    error::AppError,
    services::session_service::SessionService,
};

#[tauri::command]
pub async fn create_session(
    service: State<'_, SessionService>,
    agent: AgentKind,
    cwd: PathBuf,
    size: TerminalSizeDto,
    output: Channel<InvokeResponseBody>,
    exit: Channel<SessionExitDto>,
) -> Result<SessionDto, AppError> {
    if !cwd.is_absolute() || !cwd.is_dir() {
        return Err(AppError::InvalidDirectory(cwd.display().to_string()));
    }

    let (session, mut events) = service.create(agent, cwd, size.into()).await?;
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
    Ok(session.into())
}

#[tauri::command]
pub fn list_sessions(service: State<'_, SessionService>) -> Vec<SessionDto> {
    service.list().into_iter().map(Into::into).collect()
}

#[tauri::command]
pub fn write_session(
    service: State<'_, SessionService>,
    id: SessionId,
    data: String,
) -> Result<(), AppError> {
    service.write(id, data.into_bytes())
}

#[tauri::command]
pub fn resize_session(
    service: State<'_, SessionService>,
    id: SessionId,
    size: TerminalSizeDto,
) -> Result<(), AppError> {
    service.resize(id, size.into())
}

#[tauri::command]
pub fn stop_session(service: State<'_, SessionService>, id: SessionId) -> Result<(), AppError> {
    service.stop(id)
}
