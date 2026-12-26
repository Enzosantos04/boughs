use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    controllers::dto::{StoredWorktreeDto, WorktreeFolderDto},
    domain::session::SessionId,
    error::AppError,
    services::session_service::SessionService,
};

#[tauri::command]
pub fn get_worktree_folder(service: State<'_, Arc<SessionService>>) -> WorktreeFolderDto {
    WorktreeFolderDto::new(service.worktree_folder())
}

/// Shows it in Finder, or in what the system uses for folders.
#[tauri::command]
pub async fn open_worktree_folder(
    app: AppHandle,
    service: State<'_, Arc<SessionService>>,
) -> Result<(), AppError> {
    let folder = service.worktree_folder();
    // It only exists after the first session.
    std::fs::create_dir_all(folder).map_err(|error| AppError::Internal(error.to_string()))?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| AppError::Internal(error.to_string()))
}

/// Reads every file to add up the space, which may take a few seconds.
#[tauri::command]
pub async fn list_worktrees(
    service: State<'_, Arc<SessionService>>,
) -> Result<Vec<StoredWorktreeDto>, AppError> {
    let worktrees = service.worktrees().await?;
    Ok(worktrees.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn delete_worktree(
    service: State<'_, Arc<SessionService>>,
    id: SessionId,
) -> Result<(), AppError> {
    service.delete_worktree(id).await
}
