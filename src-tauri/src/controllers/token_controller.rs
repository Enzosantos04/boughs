use tauri::State;

use crate::{
    controllers::dto::{SessionTotalsDto, TokenReportDto},
    domain::agent::AgentKind,
    error::AppError,
    services::token_service::TokenService,
};

/// For the last days, today included. Without an agent, for all of them.
#[tauri::command]
pub async fn get_token_report(
    service: State<'_, TokenService>,
    agent: Option<AgentKind>,
    days: u32,
) -> Result<TokenReportDto, AppError> {
    let report = service.report(agent, days).await?;
    Ok(TokenReportDto::new(report, service.agents().await?))
}

#[tauri::command]
pub async fn get_session_totals(
    service: State<'_, TokenService>,
) -> Result<SessionTotalsDto, AppError> {
    Ok(service.session_totals().await?.into())
}
