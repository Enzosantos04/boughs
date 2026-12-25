use std::path::Path;

use crate::domain::{
    agent::AgentKind,
    session::{Session, SessionStatus},
    settings::{Language, Settings},
    usage::UsageWindow,
};

const DAY_HOURS: u32 = 24;

/// Shown by the system, outside the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub title: String,
    pub body: String,
}

impl Notification {
    /// `None` if the user does not want to know, or if there is nothing to tell.
    pub fn for_session(
        settings: &Settings,
        session: &Session,
        status: SessionStatus,
    ) -> Option<Self> {
        let wanted = match status {
            SessionStatus::NeedsYou | SessionStatus::Failed => settings.notify_needs_you,
            SessionStatus::Done => settings.notify_finished,
            _ => false,
        };
        let event = match (settings.language, status) {
            (Language::English, SessionStatus::NeedsYou) => "Needs you",
            (Language::English, SessionStatus::Failed) => "Failed",
            (Language::English, _) => "Finished",
            (Language::Portuguese, SessionStatus::NeedsYou) => "Precisa de você",
            (Language::Portuguese, SessionStatus::Failed) => "Falhou",
            (Language::Portuguese, _) => "Terminou",
        };
        let project = Path::new(&session.repo_path).file_name().map_or_else(
            || session.repo_path.as_str().into(),
            |name| name.to_string_lossy(),
        );
        wanted.then(|| Self {
            title: session.title(settings.language),
            body: format!("{event} · {project}"),
        })
    }

    /// `None` if the user does not want to know.
    pub fn for_usage(settings: &Settings, agent: AgentKind, window: &UsageWindow) -> Option<Self> {
        let hours = window.minutes.div_ceil(60);
        let percent = window.used_percent.round();
        let name = agent.name();
        let body = match settings.language {
            Language::English if hours < DAY_HOURS => {
                format!("{percent}% of the {hours}-hour limit is used.")
            }
            Language::English => {
                format!("{percent}% of the {}-day limit is used.", hours / DAY_HOURS)
            }
            Language::Portuguese if hours < DAY_HOURS => {
                format!("{percent}% do limite de {hours} horas já foi usado.")
            }
            Language::Portuguese => {
                format!(
                    "{percent}% do limite de {} dias já foi usado.",
                    hours / DAY_HOURS
                )
            }
        };
        settings.notify_usage.then(|| Self {
            title: name.to_string(),
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::domain::worktree::Worktree;

    fn session(prompt: Option<&str>) -> Session {
        let worktree = Worktree {
            path: "/data/storefront-1".to_string(),
            branch: "boughs/1".to_string(),
            base_branch: "main".to_string(),
        };
        let prompt = prompt.map(str::to_string);
        Session::new(
            AgentKind::Claude,
            prompt,
            "/code/storefront".into(),
            worktree,
        )
    }

    #[test]
    fn tells_only_what_the_user_wants() {
        let settings = Settings::default();
        let session = session(Some("Shipping by ZIP code\nwith tests"));
        let notify = |status| Notification::for_session(&settings, &session, status);
        let needs_you = notify(SessionStatus::NeedsYou).unwrap();
        assert_eq!(needs_you.title, "Shipping by ZIP code");
        assert_eq!(needs_you.body, "Needs you · storefront");
        assert!(notify(SessionStatus::Failed).is_some());
        assert_eq!(notify(SessionStatus::Done), None);
        assert_eq!(notify(SessionStatus::Working), None);
        assert_eq!(notify(SessionStatus::Stopped), None);
    }

    #[test]
    fn follows_the_language() {
        let settings = Settings {
            language: Language::Portuguese,
            notify_finished: true,
            ..Settings::default()
        };
        let done = Notification::for_session(&settings, &session(None), SessionStatus::Done);
        assert_eq!(done.unwrap().body, "Terminou · storefront");
        let window = |minutes| UsageWindow {
            minutes,
            used_percent: 81.6,
            resets_at: Utc::now(),
        };
        let body = |minutes| {
            Notification::for_usage(&settings, AgentKind::Claude, &window(minutes))
                .unwrap()
                .body
        };
        assert_eq!(body(300), "82% do limite de 5 horas já foi usado.");
        assert_eq!(body(10_080), "82% do limite de 7 dias já foi usado.");
    }
}
