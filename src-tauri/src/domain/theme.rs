use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::color;

/// IDs of the themes that come with the app, which are in the interface.
const BUILT_IN: [&str; 7] = [
    "boughs",
    "boughs-light",
    "ice",
    "ipe",
    "forest",
    "clay",
    "pitanga",
];
/// In characters.
const MAX_NAME: usize = 60;
const MAX_ID: usize = 100;

/// Also the format of the files that the user exports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: String,
    /// `None` in the ones that come with the app.
    pub name: Option<String>,
    /// ID of the theme it started from.
    pub based_on: Option<String>,
    pub kind: ThemeKind,
    pub line_colors: ThemeLineColors,
    pub colors: ThemeColors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeKind {
    Light,
    Dark,
}

/// What "from the theme" means for the color of the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeLineColors {
    Single,
    PerSession,
}

/// Every color is `#rrggbb`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeColors {
    pub background: String,
    pub surface: String,
    pub surface_hover: String,
    pub terminal: String,
    pub border: String,
    pub text: String,
    pub text_muted: String,
    pub line: String,
    pub line_ended: String,
    pub added: String,
    pub added_background: String,
    pub removed: String,
    pub removed_background: String,
    pub pink: String,
    pub blue: String,
    pub green: String,
    pub purple: String,
    pub orange: String,
}

impl ThemeColors {
    fn all_mut(&mut self) -> [&mut String; 18] {
        [
            &mut self.background,
            &mut self.surface,
            &mut self.surface_hover,
            &mut self.terminal,
            &mut self.border,
            &mut self.text,
            &mut self.text_muted,
            &mut self.line,
            &mut self.line_ended,
            &mut self.added,
            &mut self.added_background,
            &mut self.removed,
            &mut self.removed_background,
            &mut self.pink,
            &mut self.blue,
            &mut self.green,
            &mut self.purple,
            &mut self.orange,
        ]
    }
}

impl Theme {
    /// The theme as it is saved, or what is wrong with it.
    pub fn checked(mut self) -> Result<Self, String> {
        if self.id.trim().is_empty() || self.id.chars().count() > MAX_ID {
            return Err("its ID is not valid".to_string());
        }
        if BUILT_IN.contains(&self.id.as_str()) {
            return Err("the ones that come with Boughs cannot be changed".to_string());
        }
        let name = self.name.as_deref().unwrap_or_default().trim().to_string();
        if name.is_empty() {
            return Err("it has no name".to_string());
        }
        if name.chars().count() > MAX_NAME {
            return Err(format!("its name has more than {MAX_NAME} characters"));
        }
        self.name = Some(name);
        for color in self.colors.all_mut() {
            *color = color::from_hex(color)
                .filter(|_| color.len() == "#rrggbb".len())
                .ok_or_else(|| format!("`{color}` is not a color like `#1b1b1a`"))?;
        }
        Ok(self)
    }

    /// From the content of a file. It gets a new ID, so that it never replaces
    /// another theme. `fallback_name` is for the ones that come with the app,
    /// which are exported without a name.
    pub fn from_file(content: &str, fallback_name: &str) -> Result<Self, String> {
        let theme: ThemeFile = serde_json::from_str(content)
            .map_err(|error| format!("this file is not a theme of Boughs ({error})"))?;
        let fallback_name = || fallback_name.chars().take(MAX_NAME).collect();
        Self {
            id: Uuid::new_v4().to_string(),
            name: theme.name.or_else(|| Some(fallback_name())),
            based_on: theme.based_on,
            kind: theme.kind,
            line_colors: theme.line_colors,
            colors: theme.colors,
        }
        .checked()
    }
}

/// What matters of a theme that comes from a file.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThemeFile {
    name: Option<String>,
    based_on: Option<String>,
    kind: ThemeKind,
    line_colors: ThemeLineColors,
    colors: ThemeColors,
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn value() -> Value {
        let mut colors = serde_json::Map::new();
        for name in [
            "background",
            "surface",
            "surfaceHover",
            "terminal",
            "border",
            "text",
            "textMuted",
            "line",
            "lineEnded",
            "added",
            "addedBackground",
            "removed",
            "removedBackground",
            "pink",
            "blue",
            "green",
            "purple",
            "orange",
        ] {
            colors.insert(name.to_string(), json!("#1b1b1a"));
        }
        json!({
            "id": "mine",
            "name": "Mine",
            "basedOn": "ice",
            "kind": "light",
            "lineColors": "perSession",
            "colors": colors,
        })
    }

    fn theme() -> Theme {
        serde_json::from_value(value()).unwrap()
    }

    #[test]
    fn has_the_format_of_the_interface() {
        assert_eq!(serde_json::to_value(theme()).unwrap(), value());
    }

    #[test]
    fn cleans_what_it_accepts() {
        let mut dirty = theme();
        dirty.name = Some("  Mine ".to_string());
        dirty.colors.pink = "#1B1B1A".to_string();
        assert_eq!(dirty.checked(), Ok(theme()));
    }

    #[test]
    fn refuses_a_wrong_theme() {
        let refused = |change: fn(&mut Theme)| {
            let mut theme = theme();
            change(&mut theme);
            assert!(theme.checked().is_err());
        };
        refused(|theme| theme.id = " ".to_string());
        refused(|theme| theme.id = "a".repeat(MAX_ID + 1));
        refused(|theme| theme.id = "boughs-light".to_string());
        refused(|theme| theme.name = None);
        refused(|theme| theme.name = Some(" ".to_string()));
        refused(|theme| theme.name = Some("é".repeat(MAX_NAME + 1)));
        refused(|theme| theme.colors.line = "#fff".to_string());
        refused(|theme| theme.colors.line = " #1b1b1".to_string());
        refused(|theme| theme.colors.orange = "red".to_string());
    }

    #[test]
    fn reads_a_file() {
        let mut file = value();
        file["future"] = json!(1);
        let read = Theme::from_file(&file.to_string(), "file").unwrap();
        assert_ne!(read.id, "mine");
        assert_eq!(
            Theme {
                id: "mine".to_string(),
                ..read
            },
            theme()
        );

        // A theme that comes with the app.
        file["id"] = json!("ice");
        file["name"] = Value::Null;
        let read = Theme::from_file(&file.to_string(), "ice").unwrap();
        assert_eq!(read.name.as_deref(), Some("ice"));
        assert!(Theme::from_file(&file.to_string(), "").is_err());
    }

    #[test]
    fn refuses_a_file_that_is_not_a_theme() {
        let mut other_kind = value();
        other_kind["kind"] = json!("sepia");
        let mut other_lines = value();
        other_lines["lineColors"] = json!("theme");
        let mut no_colors = value();
        no_colors["colors"] = json!({});
        for file in [other_kind, other_lines, no_colors, json!([]), json!("a")] {
            let error = Theme::from_file(&file.to_string(), "file").unwrap_err();
            assert!(error.contains("not a theme"), "{error}");
        }
        assert!(Theme::from_file("", "file").is_err());
    }
}
