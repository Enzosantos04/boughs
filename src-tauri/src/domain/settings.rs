use serde::{Deserialize, Serialize};

/// What the user can choose. A setting that is missing, from before it
/// existed, gets its default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub notify_needs_you: bool,
    pub notify_finished: bool,
    /// When the usage of a plan goes over `usage::HIGH_PERCENT`.
    pub notify_usage: bool,
    pub timeline_range: TimelineRange,
    /// Whether the footer shows the usage.
    pub show_usage: bool,
    /// Whether a new session gets its own copy of the project, instead of working
    /// in the folder of the user. It is the last choice they made.
    pub separate_copy: bool,
    /// Whether a session gets the tools to start others.
    pub orchestration: bool,
    /// How far the sessions that others started go: with 1, they start no more.
    pub orchestration_levels: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    English,
    Portuguese,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimelineRange {
    TwoHours,
    EightHours,
    OneDay,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::English,
            notify_needs_you: true,
            notify_finished: false,
            notify_usage: true,
            timeline_range: TimelineRange::TwoHours,
            show_usage: true,
            separate_copy: false,
            orchestration: true,
            orchestration_levels: 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_setting_gets_its_default() {
        let saved = r#"{ "language": "portuguese", "showUsage": false, "gone": 1 }"#;
        let expected = Settings {
            language: Language::Portuguese,
            show_usage: false,
            ..Settings::default()
        };
        assert_eq!(serde_json::from_str::<Settings>(saved).unwrap(), expected);
    }
}
