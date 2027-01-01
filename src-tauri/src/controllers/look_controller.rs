use std::path::PathBuf;

use tauri::WebviewWindow;

use crate::{
    domain::{
        font::Font,
        imported_look::{ImportedLook, OtherTerminal},
    },
    error::AppError,
    services::look_service,
};

#[tauri::command]
pub async fn list_fonts() -> Result<Vec<Font>, AppError> {
    look_service::fonts().await
}

/// Only reads the files of the other terminal.
#[tauri::command]
pub async fn import_terminal_look(
    window: WebviewWindow,
    terminal: OtherTerminal,
    path: Option<PathBuf>,
) -> Result<ImportedLook, AppError> {
    let dark = window
        .theme()
        .map_or(true, |theme| theme != tauri::Theme::Light);
    look_service::import(terminal, path, dark).await
}
