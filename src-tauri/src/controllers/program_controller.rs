use tauri::State;

use crate::{
    controllers::dto::{ProgramDto, ProgramsDto},
    error::AppError,
    services::{project_service::ProjectService, session_service::SessionService},
};

/// Whether what Boughs needs is installed. May take a few seconds the first time.
#[tauri::command]
pub async fn check_programs(
    sessions: State<'_, SessionService>,
    projects: State<'_, ProjectService>,
) -> Result<ProgramsDto, AppError> {
    let (claude, git) = tokio::join!(sessions.claude_version(), projects.check_git());
    Ok(ProgramsDto {
        claude: ProgramDto::new(claude.map(Some)),
        git: ProgramDto::new(git.map(|()| None)),
    })
}
