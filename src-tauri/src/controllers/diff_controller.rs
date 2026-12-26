use std::sync::Arc;

use tauri::State;

use crate::{
    controllers::dto::{DiffDto, FileDiffDto},
    domain::session::SessionId,
    error::AppError,
    services::session_service::SessionService,
};

#[tauri::command]
pub async fn get_diff(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
) -> Result<DiffDto, AppError> {
    service.diff(id).await.map(Into::into)
}

#[tauri::command]
pub async fn get_file_diff(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
    path: String,
    old_path: Option<String>,
) -> Result<FileDiffDto, AppError> {
    service.file_diff(id, path, old_path).await.map(Into::into)
}

/// `message` is for the commit of what is still pending in the session.
#[tauri::command]
pub async fn merge_session(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
    message: String,
) -> Result<(), AppError> {
    let message = Some(message.trim().to_string()).filter(|message| !message.is_empty());
    service.merge(id, message).await
}
