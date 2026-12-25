use std::path::Path;

use tauri::State;

use crate::{
    controllers::dto::ProjectDto, error::AppError, services::session_service::SessionService,
};

/// Also accepts a folder inside the repository.
#[tauri::command]
pub async fn get_project(
    service: State<'_, SessionService>,
    folder: String,
) -> Result<ProjectDto, AppError> {
    let folder = valid_folder(folder)?;
    Ok(service.project(folder).await?.into())
}

pub fn valid_folder(folder: String) -> Result<String, AppError> {
    let path = Path::new(&folder);
    if path.is_absolute() && path.is_dir() {
        Ok(folder)
    } else {
        Err(AppError::InvalidDirectory(folder))
    }
}
