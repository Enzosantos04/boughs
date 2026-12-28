use std::sync::Arc;

use tauri::{AppHandle, State, ipc::Response};
use tauri_plugin_opener::OpenerExt;

use crate::{
    controllers::dto::{FoundPathDto, OpenedPathDto},
    domain::session::SessionId,
    error::AppError,
    services::{file_service::FileService, session_service::SessionService},
};

/// Which texts of the terminal are paths that exist.
#[tauri::command]
pub async fn find_paths(
    sessions: State<'_, Arc<SessionService>>,
    files: State<'_, FileService>,
    id: SessionId,
    candidates: Vec<String>,
) -> Result<Vec<FoundPathDto>, AppError> {
    let session = sessions.find(id).await?;
    let found = files.find(session.working_dir(), candidates).await?;
    Ok(found.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn read_path(
    sessions: State<'_, Arc<SessionService>>,
    files: State<'_, FileService>,
    id: SessionId,
    path: String,
) -> Result<OpenedPathDto, AppError> {
    let session = sessions.find(id).await?;
    Ok(files.read(session.working_dir(), path).await?.into())
}

/// Its bytes, without turning them into JSON.
#[tauri::command]
pub async fn read_image(
    sessions: State<'_, Arc<SessionService>>,
    files: State<'_, FileService>,
    id: SessionId,
    path: String,
) -> Result<Response, AppError> {
    let session = sessions.find(id).await?;
    let bytes = files.read_image(session.working_dir(), path).await?;
    Ok(Response::new(bytes))
}

/// Opens it in the app that the system uses for it. Refuses programs.
#[tauri::command]
pub async fn open_path(
    app: AppHandle,
    sessions: State<'_, Arc<SessionService>>,
    files: State<'_, FileService>,
    id: SessionId,
    path: String,
) -> Result<(), AppError> {
    let session = sessions.find(id).await?;
    let path = files.path_to_open(session.working_dir(), path).await?;
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|error| AppError::Internal(error.to_string()))
}

/// Shows it in Explorer, in Finder or in what the system uses for folders.
#[tauri::command]
pub async fn reveal_path(
    app: AppHandle,
    sessions: State<'_, Arc<SessionService>>,
    files: State<'_, FileService>,
    id: SessionId,
    path: String,
) -> Result<(), AppError> {
    let session = sessions.find(id).await?;
    let path = files.path_to_reveal(session.working_dir(), path).await?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|error| AppError::Internal(error.to_string()))
}
