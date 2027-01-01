use std::{path::Path, sync::Arc};

use tauri::State;

use crate::{
    controllers::dto::{ProjectDto, RecentProjectDto, SuggestedProjectDto},
    error::AppError,
    services::{project_service::ProjectService, session_service::SessionService},
};

/// Also accepts a folder inside the repository.
#[tauri::command]
pub async fn get_project(
    service: State<'_, ProjectService>,
    folder: String,
) -> Result<ProjectDto, AppError> {
    let folder = valid_folder(folder)?;
    Ok(service.find(folder).await?.into())
}

/// Like `get_project`, and remembers that the user opened it.
#[tauri::command]
pub async fn open_project(
    service: State<'_, ProjectService>,
    folder: String,
) -> Result<ProjectDto, AppError> {
    let folder = valid_folder(folder)?;
    Ok(service.open(folder).await?.into())
}

#[tauri::command]
pub async fn list_projects(
    service: State<'_, ProjectService>,
) -> Result<Vec<RecentProjectDto>, AppError> {
    let projects = service.list().await?;
    Ok(projects.into_iter().map(Into::into).collect())
}

/// Nothing is deleted from the disk. Fails if there are open sessions, unless
/// `end_sessions` says to end them.
#[tauri::command]
pub async fn remove_project(
    service: State<'_, ProjectService>,
    sessions: State<'_, Arc<SessionService>>,
    path: String,
    end_sessions: bool,
) -> Result<(), AppError> {
    service.remove(&sessions, &path, end_sessions).await
}

/// Undoes `remove_project`.
#[tauri::command]
pub async fn restore_project(
    service: State<'_, ProjectService>,
    path: String,
) -> Result<(), AppError> {
    service.restore(&path).await
}

/// Saves the order of the list.
#[tauri::command]
pub async fn reorder_projects(
    service: State<'_, ProjectService>,
    paths: Vec<String>,
) -> Result<(), AppError> {
    service.reorder(&paths).await
}

/// Repositories where the user has run Claude Code, for the first run.
#[tauri::command]
pub async fn list_suggested_projects(
    service: State<'_, ProjectService>,
) -> Result<Vec<SuggestedProjectDto>, AppError> {
    let projects = service.suggestions().await?;
    Ok(projects.into_iter().map(Into::into).collect())
}

pub fn valid_folder(folder: String) -> Result<String, AppError> {
    let path = Path::new(&folder);
    if path.is_absolute() && path.is_dir() {
        Ok(folder)
    } else {
        Err(AppError::InvalidDirectory(folder))
    }
}
