use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use chrono::Utc;
use tokio::sync::{OnceCell, watch};

use crate::{
    domain::{
        agent::AgentKind,
        session::SessionId,
        usage::{self, Usage, UsageWindow},
    },
    error::AppError,
    infra::{
        codex,
        executables::{self, CodexExecutable},
    },
    repositories::usage_repository::UsageRepository,
    services::{blocking, notification_service::NotificationService},
};

/// How much of the user's plans was used.
pub struct UsageService {
    repository: UsageRepository,
    notifications: Arc<NotificationService>,
    /// What each session last said about each limit.
    reported: Mutex<HashMap<(SessionId, u32), UsageWindow>>,
    /// `None` if it is not installed.
    codex: OnceCell<Option<CodexExecutable>>,
    changed: watch::Sender<()>,
}

impl UsageService {
    pub fn new(repository: UsageRepository, notifications: Arc<NotificationService>) -> Self {
        Self {
            repository,
            notifications,
            reported: Mutex::default(),
            codex: OnceCell::new(),
            changed: watch::Sender::new(()),
        }
    }

    /// Notified whenever `claude` has something new.
    pub fn changes(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// Saves what a Claude Code session reports. A session only learns about the
    /// limits when it gets a response, and repeats the same thing until the next
    /// one. Repeated values are ignored, because another session may know better.
    pub async fn record(
        &self,
        session: SessionId,
        windows: Vec<UsageWindow>,
    ) -> Result<(), AppError> {
        let news: Vec<_> = {
            let mut reported = self.reported.lock().unwrap_or_else(PoisonError::into_inner);
            let is_new = |window: &UsageWindow| {
                reported.insert((session, window.minutes), *window) != Some(*window)
            };
            windows.into_iter().filter(is_new).collect()
        };
        if news.is_empty() {
            return Ok(());
        }
        self.save(AgentKind::Claude, news).await?;
        self.changed.send_replace(());
        Ok(())
    }

    /// Notifies when a limit goes over the mark, once until it resets.
    async fn save(
        &self,
        agent: AgentKind,
        windows: Vec<UsageWindow>,
    ) -> Result<Vec<Usage>, AppError> {
        let updated_at = Utc::now();
        let before = self.repository.list(agent).await?;
        let was_high = |minutes| {
            before.iter().any(|Usage { window, .. }| {
                window.minutes == minutes && window.is_high() && window.resets_at > updated_at
            })
        };
        let mut saved = Vec::new();
        for window in windows {
            let usage = Usage { window, updated_at };
            self.repository.save(agent, usage).await?;
            if window.is_high() && window.resets_at > updated_at && !was_high(window.minutes) {
                self.notifications.usage_is_high(agent, &window).await;
            }
            saved.push(usage);
        }
        Ok(saved)
    }

    /// As of the last response of any session. Leaves out limits that have reset
    /// since then.
    pub async fn claude(&self) -> Result<Vec<Usage>, AppError> {
        let now = Utc::now();
        let mut usage = self.repository.list(AgentKind::Claude).await?;
        usage.retain(|usage| usage.window.resets_at > now);
        Ok(usage)
    }

    /// Asks Codex, which asks its server. Empty if it is not installed.
    pub async fn codex(&self) -> Result<Vec<Usage>, AppError> {
        let find = || blocking(|| Ok(executables::find_codex().ok()));
        let Some(codex) = self.codex.get_or_try_init(find).await?.clone() else {
            return Ok(Vec::new());
        };
        let result = blocking(move || codex::rate_limits(&codex)).await?;
        self.save(AgentKind::Codex, usage::from_codex(&result))
            .await
    }
}
