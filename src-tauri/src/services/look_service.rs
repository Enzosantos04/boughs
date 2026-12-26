//! What Boughs can copy from the system for its look.

use std::path::PathBuf;

use crate::{
    domain::{
        font::Font,
        imported_look::{ImportedLook, OtherTerminal},
    },
    error::AppError,
    infra::{fonts, ghostty::Ghostty, warp::Warp},
    services::blocking,
};

/// The families installed in the system, by name.
pub async fn fonts() -> Result<Vec<Font>, AppError> {
    blocking(|| Ok(fonts::list())).await
}

/// `path` is for a file the user chose, instead of the usual place. `dark` is
/// the look of the system, because each one may have its own theme.
pub async fn import(
    terminal: OtherTerminal,
    path: Option<PathBuf>,
    dark: bool,
) -> Result<ImportedLook, AppError> {
    blocking(move || {
        let path = path.as_deref();
        let look = match terminal {
            OtherTerminal::Ghostty => Ghostty::installed().look(path, dark),
            OtherTerminal::Warp => Warp::installed().look(path, dark),
        };
        look.map(ImportedLook::within_limits)
            .map_err(AppError::TerminalSettings)
    })
    .await
}
