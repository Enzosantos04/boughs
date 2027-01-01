use serde::{Deserialize, Serialize};

/// What the user can choose. A setting that is missing, from before it
/// existed, gets its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub notify_needs_you: bool,
    pub finished_notices: FinishedNotices,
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
    pub appearance: Appearance,
    pub terminal: TerminalLook,
}

/// Only the interface uses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub mode: AppearanceMode,
    /// ID of the theme for when the look is light, built in or made by the user.
    pub light_theme: String,
    pub dark_theme: String,
    pub line_colors: LineColors,
    pub line_width: LineWidth,
    pub button_color: ButtonColor,
    pub reduce_motion: bool,
    /// `None` for the one of the system.
    pub font: Option<String>,
    pub text_size: TextSize,
    pub density: Density,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TerminalLook {
    /// Whether it uses `colors` instead of the ones of the theme.
    pub own_colors: bool,
    pub colors: Option<TerminalColors>,
    /// `None` for the default one.
    pub font: Option<String>,
    pub font_size: f64,
    pub line_height: f64,
    pub bright_bold: bool,
    pub minimum_contrast: bool,
    pub cursor: CursorShape,
    pub cursor_blink: bool,
    pub padding: u8,
    /// From 0 to 1.
    pub background_opacity: f64,
}

/// Every color is `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalColors {
    pub background: String,
    pub foreground: String,
    pub cursor: String,
    /// The 8 normal colors and then the 8 bright ones.
    pub ansi: [String; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppearanceMode {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineColors {
    Theme,
    Single,
    PerSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LineWidth {
    Thin,
    Medium,
    Thick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonColor {
    Theme,
    Pink,
    Blue,
    Green,
    Purple,
    Orange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    Smaller,
    Standard,
    Larger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Density {
    Compact,
    Standard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CursorShape {
    Block,
    Bar,
    Underline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    English,
    Portuguese,
}

/// When the user wants to know that work is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FinishedNotices {
    Never,
    /// Once, when a session and the ones it started are done.
    AllDone,
    /// Also when each session that another one started is done.
    EachSubagent,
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
            finished_notices: FinishedNotices::AllDone,
            notify_usage: true,
            timeline_range: TimelineRange::TwoHours,
            show_usage: true,
            separate_copy: false,
            orchestration: true,
            orchestration_levels: 4,
            appearance: Appearance::default(),
            terminal: TerminalLook::default(),
        }
    }
}

/// The look the app had before there were themes.
impl Default for Appearance {
    fn default() -> Self {
        Self {
            mode: AppearanceMode::Dark,
            light_theme: "boughs-light".to_string(),
            dark_theme: "boughs".to_string(),
            line_colors: LineColors::Theme,
            line_width: LineWidth::Thick,
            button_color: ButtonColor::Theme,
            reduce_motion: false,
            font: None,
            text_size: TextSize::Standard,
            density: Density::Standard,
        }
    }
}

impl Default for TerminalLook {
    fn default() -> Self {
        Self {
            own_colors: false,
            colors: None,
            font: None,
            font_size: 12.0,
            line_height: 1.2,
            bright_bold: true,
            minimum_contrast: false,
            cursor: CursorShape::Block,
            cursor_blink: false,
            padding: 16,
            background_opacity: 1.0,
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

    #[test]
    fn the_old_choice_about_finished_sessions_gives_way_to_the_default() {
        for old in [true, false] {
            let saved = format!(r#"{{ "notifyFinished": {old}, "showUsage": false }}"#);
            let settings: Settings = serde_json::from_str(&saved).unwrap();
            assert_eq!(settings.finished_notices, FinishedNotices::AllDone);
            assert!(!settings.show_usage);
        }
    }
}
