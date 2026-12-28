use std::path::Path;

use crate::domain::{
    agent::AgentKind,
    round::Finished,
    session::{Session, SessionId, SessionStatus},
    settings::{FinishedNotices, Language, Settings},
    usage::UsageWindow,
};

const DAY_HOURS: u32 = 24;

/// Shown by the system, outside the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// The session to open with a click. `None` if it is not about one.
    pub session_id: Option<SessionId>,
    pub title: String,
    pub body: String,
}

impl Notification {
    /// For a session that stopped before the end of its work. `None` if the user
    /// does not want to know, or if there is nothing to tell.
    pub fn for_status(
        settings: &Settings,
        session: &Session,
        status: SessionStatus,
    ) -> Option<Self> {
        let event = match (settings.language, status) {
            (Language::English, SessionStatus::NeedsYou) => "Needs you",
            (Language::English, SessionStatus::Failed) => "Failed",
            (Language::Portuguese, SessionStatus::NeedsYou) => "Precisa de você",
            (Language::Portuguese, SessionStatus::Failed) => "Falhou",
            _ => return None,
        };
        settings
            .notify_needs_you
            .then(|| Self::about(settings, session, event))
    }

    /// `None` if the user does not want to know.
    pub fn for_finished(
        settings: &Settings,
        session: &Session,
        finished: Finished,
    ) -> Option<Self> {
        let wanted = match settings.finished_notices {
            FinishedNotices::Never => false,
            FinishedNotices::AllDone => matches!(finished, Finished::Main { .. }),
            FinishedNotices::EachSubagent => true,
        };
        wanted.then(|| {
            Self::about(
                settings,
                session,
                &finished_text(settings.language, finished),
            )
        })
    }

    fn about(settings: &Settings, session: &Session, event: &str) -> Self {
        let project = Path::new(&session.repo_path).file_name().map_or_else(
            || session.repo_path.as_str().into(),
            |name| name.to_string_lossy(),
        );
        Self {
            session_id: Some(session.id),
            title: session.title(settings.language),
            body: format!("{event} · {project}"),
        }
    }

    /// Whether the user already sees what it tells. `on_screen` is the session
    /// that the window shows.
    pub fn is_seen(&self, is_focused: bool, on_screen: Option<SessionId>) -> bool {
        is_focused && (self.session_id.is_none() || self.session_id == on_screen)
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
            session_id: None,
            title: name.to_string(),
            body,
        })
    }
}

fn finished_text(language: Language, finished: Finished) -> String {
    match (language, finished) {
        (Language::English, Finished::Main { subagents: 0 }) => "Finished".into(),
        (Language::English, Finished::Main { subagents: 1 }) => "The subagent finished".into(),
        (Language::English, Finished::Main { subagents }) => {
            format!("The {subagents} subagents finished")
        }
        (Language::English, Finished::Subagent { remaining: 0 }) => {
            "Subagent finished, none left".into()
        }
        (Language::English, Finished::Subagent { remaining }) => {
            format!("Subagent finished, {remaining} left")
        }
        (Language::Portuguese, Finished::Main { subagents: 0 }) => "Terminou".into(),
        (Language::Portuguese, Finished::Main { subagents: 1 }) => "O subagente terminou".into(),
        (Language::Portuguese, Finished::Main { subagents }) => {
            format!("Os {subagents} subagentes terminaram")
        }
        (Language::Portuguese, Finished::Subagent { remaining: 0 }) => {
            "Subagente terminou, não falta nenhum".into()
        }
        (Language::Portuguese, Finished::Subagent { remaining: 1 }) => {
            "Subagente terminou, falta 1".into()
        }
        (Language::Portuguese, Finished::Subagent { remaining }) => {
            format!("Subagente terminou, faltam {remaining}")
        }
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
    fn tells_at_once_what_stops_a_session() {
        let mut settings = Settings::default();
        let session = session(Some("Shipping by ZIP code\nwith tests"));
        let notify = |settings: &Settings, status| {
            Notification::for_status(settings, &session, status).map(|notification| {
                assert_eq!(notification.session_id, Some(session.id));
                assert_eq!(notification.title, "Shipping by ZIP code");
                notification.body
            })
        };
        let body = |settings: &Settings, status| notify(settings, status).unwrap();
        assert_eq!(
            body(&settings, SessionStatus::NeedsYou),
            "Needs you · storefront"
        );
        assert_eq!(
            body(&settings, SessionStatus::Failed),
            "Failed · storefront"
        );
        for status in [
            SessionStatus::Working,
            SessionStatus::Done,
            SessionStatus::Stopped,
        ] {
            assert_eq!(notify(&settings, status), None);
        }

        settings.language = Language::Portuguese;
        assert_eq!(
            body(&settings, SessionStatus::NeedsYou),
            "Precisa de você · storefront"
        );
        assert_eq!(
            body(&settings, SessionStatus::Failed),
            "Falhou · storefront"
        );
        settings.notify_needs_you = false;
        assert_eq!(notify(&settings, SessionStatus::NeedsYou), None);
        assert_eq!(notify(&settings, SessionStatus::Failed), None);
    }

    #[test]
    fn tells_what_finished_in_both_languages() {
        let texts = |finished| {
            [Language::English, Language::Portuguese].map(|language| {
                let settings = Settings {
                    language,
                    finished_notices: FinishedNotices::EachSubagent,
                    ..Settings::default()
                };
                let session = session(Some("Checkout"));
                let notification = Notification::for_finished(&settings, &session, finished);
                notification.unwrap().body
            })
        };
        let main = |subagents| texts(Finished::Main { subagents });
        assert_eq!(main(0), ["Finished · storefront", "Terminou · storefront"]);
        assert_eq!(
            main(1),
            [
                "The subagent finished · storefront",
                "O subagente terminou · storefront"
            ]
        );
        assert_eq!(
            main(3),
            [
                "The 3 subagents finished · storefront",
                "Os 3 subagentes terminaram · storefront"
            ]
        );
        let subagent = |remaining| texts(Finished::Subagent { remaining });
        assert_eq!(
            subagent(0),
            [
                "Subagent finished, none left · storefront",
                "Subagente terminou, não falta nenhum · storefront"
            ]
        );
        assert_eq!(
            subagent(1),
            [
                "Subagent finished, 1 left · storefront",
                "Subagente terminou, falta 1 · storefront"
            ]
        );
        assert_eq!(
            subagent(2),
            [
                "Subagent finished, 2 left · storefront",
                "Subagente terminou, faltam 2 · storefront"
            ]
        );
    }

    #[test]
    fn the_user_chooses_what_to_know_about_the_end() {
        let wanted = |finished_notices| {
            let settings = Settings {
                finished_notices,
                ..Settings::default()
            };
            [
                Finished::Main { subagents: 2 },
                Finished::Subagent { remaining: 1 },
            ]
            .map(|finished| {
                Notification::for_finished(&settings, &session(None), finished).is_some()
            })
        };
        assert_eq!(wanted(FinishedNotices::Never), [false, false]);
        assert_eq!(wanted(FinishedNotices::AllDone), [true, false]);
        assert_eq!(wanted(FinishedNotices::EachSubagent), [true, true]);
    }

    #[test]
    fn only_the_session_on_screen_is_seen() {
        let settings = Settings::default();
        let session = session(None);
        let failed = Notification::for_status(&settings, &session, SessionStatus::Failed).unwrap();
        let other = Some(SessionId::generate());
        assert!(failed.is_seen(true, Some(session.id)));
        assert!(!failed.is_seen(true, other));
        assert!(!failed.is_seen(true, None));
        assert!(!failed.is_seen(false, Some(session.id)));

        let usage = Notification {
            session_id: None,
            ..failed
        };
        assert!(usage.is_seen(true, other));
        assert!(!usage.is_seen(false, None));
    }

    #[test]
    fn tells_the_usage_in_the_language_of_the_user() {
        let settings = Settings {
            language: Language::Portuguese,
            ..Settings::default()
        };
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
