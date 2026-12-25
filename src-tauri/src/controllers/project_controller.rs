use std::path::Path;

use tauri::State;

use crate::{
    controllers::dto::{ProjectDto, RecentProjectDto},
    error::AppError,
    services::project_service::ProjectService,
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

pub fn valid_folder(folder: String) -> Result<String, AppError> {
    let path = Path::new(&folder);
    if path.is_absolute() && path.is_dir() {
        Ok(folder)
    } else {
        Err(AppError::InvalidDirectory(folder))
    }
}
