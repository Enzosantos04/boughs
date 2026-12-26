use std::sync::Arc;

use tauri::State;

use crate::{
    controllers::dto::{ProgramDto, ProgramsDto},
    error::AppError,
    services::{claude_service::ClaudeService, project_service::ProjectService},
};

/// Whether what Boughs needs is installed. May take a few seconds the first time.
#[tauri::command]
pub async fn check_programs(
    claude: State<'_, Arc<ClaudeService>>,
    projects: State<'_, ProjectService>,
) -> Result<ProgramsDto, AppError> {
    let (claude, git) = tokio::join!(claude.executable(), projects.git_program());
    Ok(ProgramsDto {
        claude: ProgramDto::new(
            claude.map(|claude| (claude.program.clone(), Some(claude.version.clone()))),
        ),
        git: ProgramDto::new(git.map(|path| (path, None))),
    })
}

/// Installs Claude Code, or updates it. Takes minutes.
#[tauri::command]
pub async fn install_claude(claude: State<'_, Arc<ClaudeService>>) -> Result<(), AppError> {
    claude.install().await
}

/// Whether Claude Code has an account to use.
#[tauri::command]
pub async fn is_signed_in(claude: State<'_, Arc<ClaudeService>>) -> Result<bool, AppError> {
    claude.is_signed_in().await
}

/// Opens the browser and does not wait for the user to finish.
#[tauri::command]
pub async fn sign_in(claude: State<'_, Arc<ClaudeService>>) -> Result<(), AppError> {
    claude.sign_in().await
}
