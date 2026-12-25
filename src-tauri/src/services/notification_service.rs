use std::sync::Arc;

use tokio::sync::mpsc;

use crate::{
    domain::{
        agent::AgentKind,
        notification::Notification,
        session::{Session, SessionStatus},
        usage::UsageWindow,
    },
    services::settings_service::SettingsService,
};

/// Tells the user what happens while they are in another app.
pub struct NotificationService {
    settings: Arc<SettingsService>,
    sender: mpsc::UnboundedSender<Notification>,
}

impl NotificationService {
    /// Whoever has the receiver shows the notifications.
    pub fn new(settings: Arc<SettingsService>) -> (Self, mpsc::UnboundedReceiver<Notification>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        (Self { settings, sender }, receiver)
    }

    pub async fn session_changed(&self, session: &Session, status: SessionStatus) {
        let settings = self.settings.current().await;
        self.send(Notification::for_session(&settings, session, status));
    }

    pub async fn usage_is_high(&self, agent: AgentKind, window: &UsageWindow) {
        let settings = self.settings.current().await;
        self.send(Notification::for_usage(&settings, agent, window));
    }

    fn send(&self, notification: Option<Notification>) {
        if let Some(notification) = notification {
            // Fails only when the app is closing.
            let _ = self.sender.send(notification);
        }
    }
}
