//! Reads the look of Warp, and never writes in its files. The paths are in
//! https://docs.warp.dev/terminal/settings/file-locations.

use std::{
    env,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use toml::{Table, Value};

use crate::{
    domain::{
        color,
        imported_look::ImportedLook,
        settings::{CursorShape, TerminalColors},
    },
    infra::disk,
};

/// In bytes, of each file.
const MAX_FILE: u64 = 1024 * 1024;

/// Where its files are.
pub struct Warp {
    home: PathBuf,
    /// The first one with settings wins.
    channels: Vec<Channel>,
}

/// The stable Warp and its preview have their own files.
struct Channel {
    settings: PathBuf,
    themes: PathBuf,
}

impl Warp {
    pub fn installed() -> Self {
        let home = env::home_dir().unwrap_or_default();
        let folder = |variable, default: &str| {
            disk::folder_in(variable).unwrap_or_else(|| home.join(default))
        };
        let channels = if cfg!(target_os = "macos") {
            [".warp", ".warp-preview"]
                .map(|name| Channel::new(&home.join(name), &home.join(name)))
                .into()
        } else if cfg!(windows) {
            let local = folder("LOCALAPPDATA", "AppData/Local").join("warp");
            let roaming = folder("APPDATA", "AppData/Roaming").join("warp");
            ["Warp", "WarpPreview"]
                .map(|name| {
                    Channel::new(
                        &local.join(name).join("config"),
                        &roaming.join(name).join("data"),
                    )
                })
                .into()
        } else {
            let config = folder("XDG_CONFIG_HOME", ".config");
            let data = folder("XDG_DATA_HOME", ".local/share");
            ["warp-terminal", "warp-terminal-preview"]
                .map(|name| Channel::new(&config.join(name), &data.join(name)))
                .into()
        };
        Self { home, channels }
    }

    /// `chosen` is a file to read instead of the usual one: the settings or a
    /// theme. Blocks.
    pub fn look(&self, chosen: Option<&Path>, dark: bool) -> Result<ImportedLook, String> {
        let Some(path) = chosen else {
            for channel in &self.channels {
                match disk::read_text(&channel.settings, MAX_FILE) {
                    Ok(content) => return self.settings(&content, dark),
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => return Err(error.to_string()),
                }
            }
            return Err("Warp has no settings file in its usual place".to_string());
        };
        let content = disk::read_text(path, MAX_FILE).map_err(|error| error.to_string())?;
        let is_theme = path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("yaml") || extension.eq_ignore_ascii_case("yml")
        });
        if !is_theme {
            return self.settings(&content, dark);
        }
        let colors = parse_theme(&content).ok_or("this file is not a complete theme of Warp")?;
        Ok(ImportedLook {
            colors: Some(colors),
            ..ImportedLook::default()
        })
    }

    fn settings(&self, content: &str, dark: bool) -> Result<ImportedLook, String> {
        let settings: Table = content
            .parse()
            .map_err(|_| "this file is not the settings of Warp".to_string())?;
        let find = |section: &str, name: &str| settings.get("appearance")?.get(section)?.get(name);
        let text = |section, name| find(section, name).and_then(Value::as_str);
        let look = ImportedLook {
            colors: theme_path(&find, dark).and_then(|path| self.theme(path)),
            font: text("text", "font_name").map(str::to_string),
            font_size: find("text", "font_size").and_then(number),
            cursor: match text("cursor", "cursor_display_type") {
                Some("block") => Some(CursorShape::Block),
                Some("bar") => Some(CursorShape::Bar),
                Some("underline") => Some(CursorShape::Underline),
                _ => None,
            },
            cursor_blink: match text("cursor", "cursor_blink") {
                Some("enabled") => Some(true),
                Some("disabled") => Some(false),
                _ => None,
            },
            // Warp has no setting for it.
            padding: None,
            background_opacity: find("window", "override_opacity")
                .and_then(number)
                .map(|percent| percent / 100.0),
        };
        if look.is_empty() {
            return Err(
                "Warp has its default look or one of its own themes, which cannot be copied"
                    .to_string(),
            );
        }
        Ok(look)
    }

    /// The path may be from the folder of the themes.
    fn theme(&self, path: &str) -> Option<TerminalColors> {
        let path = disk::expand_home(path, &self.home);
        self.channels
            .iter()
            .find_map(|channel| disk::read_text(&channel.themes.join(&path), MAX_FILE).ok())
            .and_then(|content| parse_theme(&content))
    }
}

impl Channel {
    fn new(config: &Path, data: &Path) -> Self {
        Self {
            settings: config.join("settings.toml"),
            themes: data.join("themes"),
        }
    }
}

/// The file of the theme in use. `None` if it comes with Warp, which keeps the
/// colors of those inside the program.
fn theme_path<'a>(find: &impl Fn(&str, &str) -> Option<&'a Value>, dark: bool) -> Option<&'a str> {
    let follows_system = find("themes", "system_theme")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let theme = if follows_system {
        find("themes", "selected_system_themes")?.get(if dark { "dark" } else { "light" })?
    } else {
        find("themes", "theme")?
    };
    theme
        .get("custom")
        .or_else(|| theme.get("custom_base16"))?
        .get("path")?
        .as_str()
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|value| value as f64))
}

/// The format is in https://docs.warp.dev/terminal/appearance/custom-themes.
#[derive(Deserialize)]
struct ThemeFile {
    background: Fill,
    foreground: String,
    accent: Option<Fill>,
    cursor: Option<Fill>,
    terminal_colors: AnsiColors,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Fill {
    Solid(String),
    Vertical { top: String, bottom: String },
    Horizontal { left: String, right: String },
}

#[derive(Deserialize)]
struct AnsiColors {
    normal: EightColors,
    bright: EightColors,
}

#[derive(Deserialize)]
struct EightColors {
    black: String,
    red: String,
    green: String,
    yellow: String,
    blue: String,
    magenta: String,
    cyan: String,
    white: String,
}

impl Fill {
    /// A terminal of Boughs has no gradients, so it gets the color in the middle.
    fn color(&self) -> Option<String> {
        match self {
            Self::Solid(color) => color::from_hex(color),
            Self::Vertical {
                top: one,
                bottom: other,
            }
            | Self::Horizontal {
                left: one,
                right: other,
            } => color::middle(&color::from_hex(one)?, &color::from_hex(other)?),
        }
    }
}

impl EightColors {
    /// In the ANSI order.
    fn into_list(self) -> [String; 8] {
        [
            self.black,
            self.red,
            self.green,
            self.yellow,
            self.blue,
            self.magenta,
            self.cyan,
            self.white,
        ]
    }
}

/// `None` if it does not have every color, because Warp has no default ones.
fn parse_theme(content: &str) -> Option<TerminalColors> {
    let theme: ThemeFile = yaml_serde::from_str(content).ok()?;
    let foreground = color::from_hex(&theme.foreground)?;
    let ansi: Option<Vec<String>> = theme
        .terminal_colors
        .normal
        .into_list()
        .iter()
        .chain(&theme.terminal_colors.bright.into_list())
        .map(|color| color::from_hex(color))
        .collect();
    Some(TerminalColors {
        background: theme.background.color()?,
        cursor: theme
            .cursor
            .or(theme.accent)
            .and_then(|fill| fill.color())
            .unwrap_or_else(|| foreground.clone()),
        foreground,
        ansi: ansi?.try_into().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    const THEME: &str = r##"
name: Mine
accent: '#268BD2'
background: '#002b36'
foreground: '#839496'
details: darker
terminal_colors:
  bright:
    black: '#000008'
    blue: '#00000c'
    cyan: '#00000e'
    green: '#00000a'
    magenta: '#00000d'
    red: '#000009'
    white: '#fff'
    yellow: '#00000b'
  normal:
    black: '#000000'
    blue: '#000004'
    cyan: '#000006'
    green: '#000002'
    magenta: '#000005'
    red: '#000001'
    white: '#000007'
    yellow: '#000003'
"##;

    fn warp(files: &[(&str, &str)]) -> (TempDir, Warp) {
        let home = TempDir::new().unwrap();
        for (path, content) in files {
            let path = home.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let channel = |name: &str| Channel::new(&home.path().join(name), &home.path().join(name));
        let warp = Warp {
            home: home.path().to_path_buf(),
            channels: vec![channel("stable"), channel("preview")],
        };
        (home, warp)
    }

    #[test]
    fn reads_a_theme() {
        let colors = parse_theme(THEME).unwrap();
        assert_eq!(colors.background, "#002b36");
        assert_eq!(colors.foreground, "#839496");
        assert_eq!(colors.cursor, "#268bd2");
        for (index, color) in colors.ansi.iter().enumerate().take(15) {
            assert_eq!(*color, format!("#{index:06x}"));
        }
        assert_eq!(colors.ansi[15], "#ffffff");

        let gradients = THEME
            .replace("'#002b36'", "{ top: '#000000', bottom: '#202020' }")
            .replace("'#268BD2'", "{ left: '#000000', right: '#404040' }");
        let colors = parse_theme(&gradients).unwrap();
        assert_eq!(colors.background, "#101010");
        assert_eq!(colors.cursor, "#202020");
    }

    #[test]
    fn needs_every_color() {
        assert_eq!(
            parse_theme(&THEME.replace("    red: '#000001'\n", "")),
            None
        );
        assert_eq!(parse_theme(&THEME.replace("#839496", "red")), None);
        assert_eq!(parse_theme(""), None);
    }

    #[test]
    fn reads_the_settings() {
        let settings = r#"
            [appearance.text]
            font_name = "Hack"
            font_size = 15
            [appearance.themes]
            theme = { custom = { name = "Mine", path = "PATH" } }
            [appearance.cursor]
            cursor_display_type = "underline"
            cursor_blink = "disabled"
            [appearance.window]
            override_opacity = 85
        "#;
        // From the folder of the themes and from the one of the user.
        for path in ["mine.yaml", "~/stable/themes/mine.yaml"] {
            let (_home, warp) = warp(&[
                ("stable/settings.toml", &settings.replace("PATH", path)),
                ("stable/themes/mine.yaml", THEME),
            ]);
            let expected = ImportedLook {
                colors: parse_theme(THEME),
                font: Some("Hack".to_string()),
                font_size: Some(15.0),
                cursor: Some(CursorShape::Underline),
                cursor_blink: Some(false),
                padding: None,
                background_opacity: Some(0.85),
            };
            assert_eq!(warp.look(None, true).unwrap(), expected);
        }
    }

    #[test]
    fn follows_the_look_of_the_system() {
        let (_home, warp) = warp(&[
            (
                "preview/settings.toml",
                r#"
                [appearance.text]
                font_size = 13.5
                [appearance.themes]
                theme = "dracula"
                system_theme = true
                [appearance.themes.selected_system_themes]
                light = "light"
                dark = { custom_base16 = { name = "Mine", path = "mine.yaml" } }
                "#,
            ),
            ("preview/themes/mine.yaml", THEME),
        ]);
        assert!(warp.look(None, true).unwrap().colors.is_some());
        let light = warp.look(None, false).unwrap();
        assert_eq!(light.colors, None);
        assert_eq!(light.font_size, Some(13.5));
    }

    #[test]
    fn reads_the_file_the_user_chose() {
        let (home, warp) = warp(&[
            ("mine.yaml", THEME),
            ("broken.yml", "name: Mine"),
            ("other.toml", "[appearance.text]\nfont_name = 'Hack'"),
            ("notes.txt", "nothing here"),
        ]);
        let look = |file: &str| warp.look(Some(&home.path().join(file)), true);
        assert_eq!(look("mine.yaml").unwrap().colors, parse_theme(THEME));
        assert_eq!(look("other.toml").unwrap().font.as_deref(), Some("Hack"));
        for file in ["broken.yml", "notes.txt", "gone.yaml"] {
            assert!(look(file).is_err(), "{file}");
        }
    }

    #[test]
    fn says_when_there_is_nothing() {
        let (_home, nothing) = warp(&[]);
        assert!(
            nothing
                .look(None, true)
                .unwrap_err()
                .contains("no settings")
        );
        let (_home, own_theme) = warp(&[(
            "stable/settings.toml",
            "[appearance.themes]\ntheme = 'dracula'",
        )]);
        assert!(
            own_theme
                .look(None, true)
                .unwrap_err()
                .contains("own themes")
        );
    }
}
