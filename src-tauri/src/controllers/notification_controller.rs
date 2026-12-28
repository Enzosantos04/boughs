use std::{path::PathBuf, sync::Arc};

use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::mpsc;

use crate::{
    domain::{notification::Notification, session::SessionId},
    services::notification_service::NotificationService,
};

/// Asks the interface to open a session.
const OPEN_SESSION: &str = "open-session";

/// Tells which session the window shows. Not async, so that the calls keep their
/// order.
#[tauri::command]
pub fn set_session_on_screen(service: State<'_, Arc<NotificationService>>, id: Option<SessionId>) {
    service.set_on_screen(id);
}

/// Shows the notifications in the system. `logo` is a file with the logo of the app.
pub fn show(
    app: &AppHandle,
    logo: PathBuf,
    mut notifications: mpsc::UnboundedReceiver<Notification>,
) {
    let system = System::new(app, logo);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(notification) = notifications.recv().await {
            let is_focused = app
                .webview_windows()
                .values()
                .any(|window| window.is_focused().unwrap_or(false));
            let service = app.state::<Arc<NotificationService>>();
            if !service.is_seen(&notification, is_focused) {
                system.show(&app, notification);
            }
        }
    });
}

/// After a click on a notification.
fn open(app: &AppHandle, session_id: Option<SessionId>) {
    bring_forward(app);
    if let Some(id) = session_id {
        let _ = app.emit(OPEN_SESSION, id);
    }
}

pub fn bring_forward(app: &AppHandle) {
    for window in app.webview_windows().values() {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg(windows)]
struct System(Arc<crate::infra::toast::Toasts>);

#[cfg(windows)]
impl System {
    fn new(app: &AppHandle, logo: PathBuf) -> Self {
        let toasts = crate::infra::toast::Toasts::new(&app.config().identifier, logo);
        Self(Arc::new(toasts))
    }

    fn show(&self, app: &AppHandle, notification: Notification) {
        let (toasts, app) = (self.0.clone(), app.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let id = notification.session_id;
            // The user may have turned them off in the system.
            let _ = toasts.show(&notification, move || open(&app, id));
        });
    }
}

#[cfg(not(windows))]
struct System {
    logo: PathBuf,
}

#[cfg(not(windows))]
impl System {
    /// Where the plugin keeps the session of a notification.
    const SESSION: &str = "sessionId";

    fn new(app: &AppHandle, logo: PathBuf) -> Self {
        use tauri_plugin_notification::NotificationExt;

        let handle = app.clone();
        let _ = app.notification().on_action(move |performed| {
            let id = performed
                .notification()
                .and_then(|notification| notification.extra().get(Self::SESSION))
                .and_then(|id| serde_json::from_value(id.clone()).ok());
            open(&handle, id);
        });
        Self { logo }
    }

    fn show(&self, app: &AppHandle, notification: Notification) {
        use tauri_plugin_notification::NotificationExt;

        let mut builder = app
            .notification()
            .builder()
            .title(notification.title)
            .body(notification.body);
        // macOS always shows the icon of the app.
        if cfg!(target_os = "linux") {
            builder = builder.icon(self.logo.to_string_lossy());
        }
        if let Some(id) = notification.session_id {
            builder = builder.extra(Self::SESSION, id);
        }
        // The user may have turned them off in the system.
        let _ = builder.show();
    }
}
