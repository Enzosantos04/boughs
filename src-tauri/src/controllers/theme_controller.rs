use std::path::PathBuf;

use tauri::State;

use crate::{domain::theme::Theme, error::AppError, services::theme_service::ThemeService};

#[tauri::command]
pub async fn list_themes(service: State<'_, ThemeService>) -> Result<Vec<Theme>, AppError> {
    service.list().await
}

#[tauri::command]
pub async fn save_theme(service: State<'_, ThemeService>, theme: Theme) -> Result<(), AppError> {
    service.save(theme).await
}

#[tauri::command]
pub async fn delete_theme(service: State<'_, ThemeService>, id: String) -> Result<(), AppError> {
    service.delete(&id).await
}

#[tauri::command]
pub async fn export_theme(
    service: State<'_, ThemeService>,
    theme: Theme,
    path: PathBuf,
) -> Result<(), AppError> {
    service.export(theme, path).await
}

#[tauri::command]
pub async fn import_theme(
    service: State<'_, ThemeService>,
    path: PathBuf,
) -> Result<Theme, AppError> {
    service.import(path).await
}
