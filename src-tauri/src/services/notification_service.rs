use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;

use crate::{
    domain::{
        agent::AgentKind,
        notification::Notification,
        round::Finished,
        session::{Session, SessionId, SessionStatus},
        usage::UsageWindow,
    },
    services::settings_service::SettingsService,
};

/// Tells the user what happens where they are not looking.
pub struct NotificationService {
    settings: Arc<SettingsService>,
    sender: mpsc::UnboundedSender<Notification>,
    on_screen: Mutex<Option<SessionId>>,
}

impl NotificationService {
    /// Whoever has the receiver shows the notifications.
    pub fn new(settings: Arc<SettingsService>) -> (Self, mpsc::UnboundedReceiver<Notification>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        let service = Self {
            settings,
            sender,
            on_screen: Mutex::default(),
        };
        (service, receiver)
    }

    pub async fn session_changed(&self, session: &Session, status: SessionStatus) {
        let settings = self.settings.current().await;
        self.send(Notification::for_status(&settings, session, status));
    }

    pub async fn session_finished(&self, session: &Session, finished: Finished) {
        let settings = self.settings.current().await;
        self.send(Notification::for_finished(&settings, session, finished));
    }

    pub async fn usage_is_high(&self, agent: AgentKind, window: &UsageWindow) {
        let settings = self.settings.current().await;
        self.send(Notification::for_usage(&settings, agent, window));
    }

    /// The session that the window shows, if any.
    pub fn set_on_screen(&self, id: Option<SessionId>) {
        *self
            .on_screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = id;
    }

    pub fn is_seen(&self, notification: &Notification, is_focused: bool) -> bool {
        let on_screen = *self
            .on_screen
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        notification.is_seen(is_focused, on_screen)
    }

    fn send(&self, notification: Option<Notification>) {
        if let Some(notification) = notification {
            // Fails only when the app is closing.
            let _ = self.sender.send(notification);
        }
    }
}
