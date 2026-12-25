use std::sync::Arc;

use tauri::State;

use crate::{controllers::dto::UsageDto, error::AppError, services::usage_service::UsageService};

#[tauri::command]
pub async fn get_claude_usage(
    service: State<'_, Arc<UsageService>>,
) -> Result<Vec<UsageDto>, AppError> {
    let usage = service.claude().await?;
    Ok(usage.into_iter().map(Into::into).collect())
}

/// Takes about a second, because Codex asks its server.
#[tauri::command]
pub async fn get_codex_usage(
    service: State<'_, Arc<UsageService>>,
) -> Result<Vec<UsageDto>, AppError> {
    let usage = service.codex().await?;
    Ok(usage.into_iter().map(Into::into).collect())
}
