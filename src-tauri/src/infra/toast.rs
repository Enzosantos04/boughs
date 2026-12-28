//! The notifications of Windows. The Tauri plugin leaves the logo out and, when
//! the app runs from source, signs them as Windows PowerShell.

use std::{
    env,
    path::{Path, PathBuf},
};

use tauri_winrt_notification::{IconCrop, Toast};
use windows_registry::CURRENT_USER;

use crate::domain::notification::Notification;

const APP_NAME: &str = "Boughs";
/// The installer registers the ID of the app, with a shortcut. From source there
/// is no shortcut, so this one goes to the registry.
const SOURCE_APP_ID: &str = "dev.boughs.desktop.source";

pub struct Toasts {
    app_id: String,
    logo: PathBuf,
}

impl Toasts {
    /// `app_id` is the one that the installer registers.
    pub fn new(app_id: &str, logo: PathBuf) -> Self {
        let app_id = if runs_from_source() {
            // Without it, Windows shows nothing.
            let _ = register(&logo);
            SOURCE_APP_ID
        } else {
            app_id
        };
        Self {
            app_id: app_id.to_string(),
            logo,
        }
    }

    /// Blocks for a moment.
    pub fn show(
        &self,
        notification: &Notification,
        on_click: impl Fn() + Send + 'static,
    ) -> tauri_winrt_notification::Result<()> {
        Toast::new(&self.app_id)
            .icon(&self.logo, IconCrop::Square, "")
            .title(&notification.title)
            .text1(&notification.body)
            .on_activated(move |_| {
                on_click();
                Ok(())
            })
            .show()
    }
}

fn runs_from_source() -> bool {
    cfg!(debug_assertions)
        || env::current_exe().is_ok_and(|exe| {
            exe.parent()
                .is_some_and(|folder| folder.ends_with("target/release"))
        })
}

fn register(logo: &Path) -> windows_registry::Result<()> {
    let key = CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{SOURCE_APP_ID}"))?;
    key.set_string("DisplayName", APP_NAME)?;
    key.set_string("IconUri", logo.to_string_lossy())
}
