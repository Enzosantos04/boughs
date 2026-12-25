use std::sync::Arc;

use tauri::State;

use crate::{
    domain::settings::Settings, error::AppError, services::settings_service::SettingsService,
};

#[tauri::command]
pub async fn get_settings(service: State<'_, Arc<SettingsService>>) -> Result<Settings, AppError> {
    Ok(service.current().await)
}

#[tauri::command]
pub async fn save_settings(
    service: State<'_, Arc<SettingsService>>,
    settings: Settings,
) -> Result<(), AppError> {
    service.save(settings).await
}
