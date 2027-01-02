pub mod claude_service;
pub mod file_service;
pub mod look_service;
pub mod notification_service;
pub mod orchestration_service;
pub mod project_service;
pub mod session_service;
pub mod settings_service;
pub mod theme_service;
pub mod token_service;
pub mod usage_service;
pub mod worktree_service;

use crate::error::AppError;

async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
}
