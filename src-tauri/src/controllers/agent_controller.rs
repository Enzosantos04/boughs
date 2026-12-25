use crate::{controllers::dto::AgentDto, domain::agent::AgentKind};

#[tauri::command]
pub fn list_agents() -> Vec<AgentDto> {
    AgentKind::ALL.into_iter().map(Into::into).collect()
}
