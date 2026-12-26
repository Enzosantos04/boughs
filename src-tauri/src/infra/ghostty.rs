//! Reads the look of Ghostty, and never writes in its files.
//! The format is in https://ghostty.org/docs/config/reference.

use std::{
    collections::{HashSet, VecDeque},
    env,
    path::{Path, PathBuf},
};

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

/// What Ghostty uses for the colors that nobody chose.
const BACKGROUND: &str = "#282c34";
const FOREGROUND: &str = "#ffffff";
const PALETTE: [&str; 16] = [
    "#1d1f21", "#cc6666", "#b5bd68", "#f0c674", "#81a2be", "#b294bb", "#8abeb7", "#c5c8c6",
    "#666666", "#d54e53", "#b9ca4a", "#e7c547", "#7aa6da", "#c397d8", "#70c0b1", "#eaeaea",
];

/// Where its files are.
pub struct Ghostty {
    home: PathBuf,
    /// In the order it loads them. The last ones win.
    configs: Vec<PathBuf>,
    /// Folders with themes. The first ones win.
    themes: Vec<PathBuf>,
}

impl Ghostty {
    pub fn installed() -> Self {
        let home = env::home_dir().unwrap_or_default();
        let mut config_home = disk::folder_in("XDG_CONFIG_HOME");
        if cfg!(windows) {
            config_home = config_home.or_else(|| disk::folder_in("LOCALAPPDATA"));
        }
        let user = config_home
            .unwrap_or_else(|| home.join(".config"))
            .join("ghostty");
        let mut folders = vec![user.clone()];
        let mut resources = Vec::new();
        // Ghostty gives it to the programs that run inside it.
        resources.extend(disk::folder_in("GHOSTTY_RESOURCES_DIR"));
        if cfg!(target_os = "macos") {
            folders.push(home.join("Library/Application Support/com.mitchellh.ghostty"));
            let app = "Applications/Ghostty.app/Contents/Resources/ghostty";
            resources.extend([Path::new("/").join(app), home.join(app)]);
        } else if cfg!(unix) {
            let data_home = disk::folder_in("XDG_DATA_HOME");
            resources.push(
                data_home
                    .unwrap_or_else(|| home.join(".local/share"))
                    .join("ghostty"),
            );
            let shared = env::var_os("XDG_DATA_DIRS").unwrap_or_default();
            resources.extend(
                env::split_paths(&shared)
                    .filter(|folder| folder.is_absolute())
                    .map(|folder| folder.join("ghostty")),
            );
            resources.extend(
                [
                    "/usr/local/share/ghostty",
                    "/usr/share/ghostty",
                    "/snap/ghostty/current/share/ghostty",
                ]
                .map(PathBuf::from),
            );
        }
        Self {
            home,
            // The second name is the one it uses since version 1.3.
            configs: folders
                .iter()
                .flat_map(|folder| [folder.join("config"), folder.join("config.ghostty")])
                .collect(),
            themes: [user]
                .into_iter()
                .chain(resources)
                .map(|folder| folder.join("themes"))
                .collect(),
        }
    }

    /// `chosen` is a file to read instead of the usual ones. Blocks.
    pub fn look(&self, chosen: Option<&Path>, dark: bool) -> Result<ImportedLook, String> {
        let entries = match chosen {
            Some(path) => {
                let content = disk::read_text(path, MAX_FILE).map_err(|error| error.to_string())?;
                self.with_included(vec![(path.to_path_buf(), content)])
            }
            None => self.with_included(self.usual_files()?),
        };

        let theme = entries
            .iter()
            .rfind(|(key, _)| key == "theme")
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty());
        let theme_entries = theme.map(|theme| self.theme(theme, dark));
        let theme_is_missing = matches!(theme_entries, Some(None));

        let mut options = Options::default();
        // What the user wrote goes over the theme.
        for (key, value) in theme_entries.flatten().iter().flatten().chain(&entries) {
            options.set(key, value);
        }
        let look = options.look(!theme_is_missing);
        if look.is_empty() {
            return Err(match chosen {
                Some(_) => "this file does not change the look of Ghostty".to_string(),
                None => "Ghostty has its default look, so there is nothing to copy".to_string(),
            });
        }
        Ok(look)
    }

    fn usual_files(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let mut files = Vec::new();
        let mut failure = None;
        for path in &self.configs {
            match disk::read_text(path, MAX_FILE) {
                Ok(content) => files.push((path.clone(), content)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => failure = Some(error.to_string()),
            }
        }
        if files.is_empty() {
            return Err(failure
                .unwrap_or_else(|| "Ghostty has no settings file in its usual place".to_string()));
        }
        Ok(files)
    }

    /// The entries of the files and of the ones they include, which Ghostty
    /// only loads after all the others.
    fn with_included(&self, files: Vec<(PathBuf, String)>) -> Vec<(String, String)> {
        let mut entries = Vec::new();
        let mut included = VecDeque::new();
        let mut seen = HashSet::new();
        for (path, content) in files {
            seen.insert(path.clone());
            self.add(&path, &content, &mut entries, &mut included);
        }
        while let Some(path) = included.pop_front() {
            if !seen.insert(path.clone()) {
                continue;
            }
            // Ghostty also goes on without the ones it cannot read.
            if let Ok(content) = disk::read_text(&path, MAX_FILE) {
                self.add(&path, &content, &mut entries, &mut included);
            }
        }
        entries
    }

    fn add(
        &self,
        path: &Path,
        content: &str,
        entries: &mut Vec<(String, String)>,
        included: &mut VecDeque<PathBuf>,
    ) {
        for (key, value) in parse(content) {
            if key != "config-file" {
                entries.push((key.to_string(), value.to_string()));
            } else if value.is_empty() {
                included.clear();
            } else {
                // The mark says that the file may not exist.
                let file = unquote(value.strip_prefix('?').unwrap_or(value));
                let folder = path.parent().unwrap_or(Path::new(""));
                included.push_back(folder.join(disk::expand_home(file, &self.home)));
            }
        }
    }

    /// The entries of the file of a theme. `None` if there is no such theme.
    fn theme(&self, value: &str, dark: bool) -> Option<Vec<(String, String)>> {
        let name = theme_name(value, dark)?;
        let path = disk::expand_home(name, &self.home);
        let content = if path.is_absolute() {
            disk::read_text(&path, MAX_FILE).ok()?
        } else {
            // Like Ghostty, a name never leaves the folders of the themes.
            if path.file_name()? != path.as_os_str() {
                return None;
            }
            self.themes
                .iter()
                .find_map(|folder| disk::read_text(&folder.join(&path), MAX_FILE).ok())?
        };
        Some(
            parse(&content)
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        )
    }
}

/// From `name` or `light:name,dark:other`.
fn theme_name(value: &str, dark: bool) -> Option<&str> {
    let has_drive = cfg!(windows) && value.find(':') == Some(1);
    if !value.contains(',') && (has_drive || !value.contains(':')) {
        return Some(value);
    }
    let wanted = if dark { "dark" } else { "light" };
    value.split(',').find_map(|part| {
        let (kind, name) = part.split_once(':')?;
        (kind.trim() == wanted).then(|| unquote(name.trim()))
    })
}

fn parse(content: &str) -> impl Iterator<Item = (&str, &str)> {
    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), unquote(value.trim())))
}

fn unquote(value: &str) -> &str {
    value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(value)
}

#[derive(Default)]
struct Options {
    background: Option<String>,
    foreground: Option<String>,
    cursor_color: Option<String>,
    palette: [Option<String>; 16],
    /// Whether a color is written in a way that only Ghostty understands.
    has_unknown_color: bool,
    fonts: Vec<String>,
    font_size: Option<f64>,
    cursor: Option<CursorShape>,
    cursor_blink: Option<bool>,
    padding_x: Option<f64>,
    padding_y: Option<f64>,
    background_opacity: Option<f64>,
}

impl Options {
    /// An empty value goes back to the default one.
    fn set(&mut self, key: &str, value: &str) {
        match key {
            "background" => self.background = self.color(value),
            "foreground" => self.foreground = self.color(value),
            // It may also be the color of the text below it, which is not a color.
            "cursor-color" => self.cursor_color = parse_color(value),
            "palette" if value.is_empty() => self.palette = Default::default(),
            "palette" => {
                if let Some((index, color)) = value.split_once('=')
                    && let Some(index) = parse_index(index.trim())
                    && index < self.palette.len()
                {
                    self.palette[index] = self.color(color);
                }
            }
            "font-family" if value.is_empty() => self.fonts.clear(),
            "font-family" => self.fonts.push(value.to_string()),
            "font-size" => self.font_size = value.parse().ok(),
            "cursor-style" => {
                self.cursor = match value {
                    "block" | "block_hollow" => Some(CursorShape::Block),
                    "bar" => Some(CursorShape::Bar),
                    "underline" => Some(CursorShape::Underline),
                    _ => None,
                }
            }
            "cursor-style-blink" => self.cursor_blink = value.parse().ok(),
            "window-padding-x" => self.padding_x = parse_padding(value),
            "window-padding-y" => self.padding_y = parse_padding(value),
            "background-opacity" => self.background_opacity = value.parse().ok(),
            _ => {}
        }
    }

    fn color(&mut self, value: &str) -> Option<String> {
        let color = parse_color(value);
        self.has_unknown_color |= color.is_none() && !value.is_empty();
        color
    }

    /// `can_fill` is whether the default colors are the ones Ghostty shows.
    fn look(self, can_fill: bool) -> ImportedLook {
        // Boughs has the same space on every side.
        let paddings: Vec<f64> = [self.padding_x, self.padding_y]
            .into_iter()
            .flatten()
            .collect();
        ImportedLook {
            colors: self.colors(can_fill),
            // The others are only for the characters that the first one does not have.
            font: self.fonts.into_iter().next(),
            font_size: self.font_size,
            cursor: self.cursor,
            cursor_blink: self.cursor_blink,
            padding: (!paddings.is_empty())
                .then(|| paddings.iter().sum::<f64>() / paddings.len() as f64),
            background_opacity: self.background_opacity,
        }
    }

    fn colors(&self, can_fill: bool) -> Option<TerminalColors> {
        let has_colors = [&self.background, &self.foreground, &self.cursor_color]
            .into_iter()
            .chain(&self.palette)
            .any(Option::is_some);
        if !has_colors || self.has_unknown_color {
            return None;
        }
        let fill = |color: &Option<String>, default: &str| {
            color
                .clone()
                .or_else(|| can_fill.then(|| default.to_string()))
        };
        let foreground = fill(&self.foreground, FOREGROUND)?;
        let ansi: Option<Vec<String>> = self
            .palette
            .iter()
            .zip(PALETTE)
            .map(|(color, default)| fill(color, default))
            .collect();
        Some(TerminalColors {
            background: fill(&self.background, BACKGROUND)?,
            cursor: self
                .cursor_color
                .clone()
                .unwrap_or_else(|| foreground.clone()),
            foreground,
            ansi: ansi?.try_into().ok()?,
        })
    }
}

/// With or without `#`. Of the names of colors, only the ones people do use.
fn parse_color(value: &str) -> Option<String> {
    let value = value.trim();
    match value.to_ascii_lowercase().as_str() {
        "black" => Some("#000000".to_string()),
        "white" => Some("#ffffff".to_string()),
        _ => color::from_hex(value).or_else(|| color::from_hex(&format!("#{value}"))),
    }
}

/// In decimal, or in another base with its prefix.
fn parse_index(text: &str) -> Option<usize> {
    let (digits, base) = match text.get(..2) {
        Some("0x") => (&text[2..], 16),
        Some("0o") => (&text[2..], 8),
        Some("0b") => (&text[2..], 2),
        _ => (text, 10),
    };
    usize::from_str_radix(digits, base).ok()
}

/// From one value, or from the ones of the two sides.
fn parse_padding(value: &str) -> Option<f64> {
    match value.split_once(',') {
        Some((one, other)) => {
            let one: u32 = one.trim().parse().ok()?;
            let other: u32 = other.trim().parse().ok()?;
            Some((f64::from(one) + f64::from(other)) / 2.0)
        }
        None => value.parse::<u32>().ok().map(f64::from),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    /// A computer with one place for the settings and two for the themes.
    fn ghostty(files: &[(&str, &str)]) -> (TempDir, Ghostty) {
        let home = TempDir::new().unwrap();
        for (path, content) in files {
            let path = home.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let folder = |path: &str| home.path().join(path);
        let ghostty = Ghostty {
            home: home.path().to_path_buf(),
            configs: vec![folder("ghostty/config"), folder("ghostty/config.ghostty")],
            themes: vec![folder("ghostty/themes"), folder("app/themes")],
        };
        (home, ghostty)
    }

    fn look_of(config: &str) -> Result<ImportedLook, String> {
        let (_home, ghostty) = ghostty(&[("ghostty/config", config)]);
        ghostty.look(None, true)
    }

    #[test]
    fn reads_every_option() {
        let look = look_of(
            r##"
            # comment = 1
            background = #1E1E2E
            foreground=cdd6f4
            cursor-color = "#fff"
            palette = 0=#45475A
            palette = 0xF = bac2de
            palette = 200=#123456
            font-family = "JetBrains Mono"
            font-family = Noto Sans
            font-size = 13.5
            cursor-style = bar
            cursor-style-blink = false
            window-padding-x = 10,12
            window-padding-y = 5
            background-opacity = 0.9
            keybind = ctrl+a=reload_config
            "##,
        )
        .unwrap();
        let mut ansi = PALETTE.map(str::to_string);
        ansi[0] = "#45475a".to_string();
        ansi[15] = "#bac2de".to_string();
        let expected = ImportedLook {
            colors: Some(TerminalColors {
                background: "#1e1e2e".to_string(),
                foreground: "#cdd6f4".to_string(),
                cursor: "#ffffff".to_string(),
                ansi,
            }),
            font: Some("JetBrains Mono".to_string()),
            font_size: Some(13.5),
            cursor: Some(CursorShape::Bar),
            cursor_blink: Some(false),
            padding: Some(8.0),
            background_opacity: Some(0.9),
        };
        assert_eq!(look, expected);
    }

    #[test]
    fn leaves_out_what_it_does_not_say() {
        let look = look_of("font-size = 14\nfont-family = A\nfont-family =").unwrap();
        let expected = ImportedLook {
            font_size: Some(14.0),
            ..ImportedLook::default()
        };
        assert_eq!(look, expected);
    }

    #[test]
    fn the_cursor_follows_the_text_by_default() {
        for config in [
            "foreground = #abcdef",
            "foreground = #abcdef\ncursor-color = cell-foreground",
        ] {
            let colors = look_of(config).unwrap().colors.unwrap();
            assert_eq!(colors.cursor, "#abcdef");
            assert_eq!(colors.background, BACKGROUND);
        }
    }

    #[test]
    fn does_not_guess_a_color_it_cannot_read() {
        let look = look_of("background = rebecca purple\nfont-size = 12").unwrap();
        assert_eq!(look.colors, None);
    }

    #[test]
    fn finds_the_theme_of_the_user_and_of_the_app() {
        let (_home, ghostty) = ghostty(&[
            (
                "ghostty/config",
                "background = #000001\ntheme = light:Day, dark:\"Night Owl\"",
            ),
            (
                "ghostty/themes/Night Owl",
                "background = #000002\npalette = 1=#000003",
            ),
            ("app/themes/Night Owl", "foreground = #000004"),
            ("app/themes/Day", "foreground = #000005\ntheme = Night Owl"),
        ]);
        let night = ghostty.look(None, true).unwrap().colors.unwrap();
        assert_eq!(night.background, "#000001");
        assert_eq!(night.ansi[1], "#000003");
        assert_eq!(night.foreground, FOREGROUND);
        let day = ghostty.look(None, false).unwrap().colors.unwrap();
        assert_eq!(day.background, "#000001");
        assert_eq!(day.foreground, "#000005");
    }

    #[test]
    fn without_the_theme_there_are_no_colors() {
        let (_home, ghostty) = ghostty(&[
            (
                "ghostty/config",
                "theme = ../secret\nbackground = #000001\nfont-size = 12",
            ),
            ("ghostty/secret", "foreground = #000002"),
        ]);
        assert_eq!(ghostty.look(None, true).unwrap().colors, None);
    }

    #[test]
    fn a_later_file_wins() {
        let (_home, ghostty) = ghostty(&[
            (
                "ghostty/config",
                "config-file = ?more/one\nconfig-file = gone\nfont-size = 10\ncursor-style = bar",
            ),
            ("ghostty/config.ghostty", "font-size = 11\nfont-family = A"),
            // Files that include each other must not go on forever.
            ("ghostty/more/one", "font-size = 12\nconfig-file = ~/two"),
            (
                "two",
                "font-family =\nfont-family = B\nconfig-file = ghostty/more/one",
            ),
        ]);
        let expected = ImportedLook {
            font: Some("B".to_string()),
            font_size: Some(12.0),
            cursor: Some(CursorShape::Bar),
            ..ImportedLook::default()
        };
        assert_eq!(ghostty.look(None, true).unwrap(), expected);
    }

    #[test]
    fn reads_the_file_the_user_chose() {
        let (home, ghostty) = ghostty(&[
            ("ghostty/config", "font-size = 10"),
            ("other", "font-size = 20"),
            ("notes", "nothing here"),
        ]);
        let look = |file: &str| ghostty.look(Some(&home.path().join(file)), true);
        assert_eq!(look("other").unwrap().font_size, Some(20.0));
        assert!(look("notes").is_err());
        assert!(look("gone").is_err());
    }

    #[test]
    fn says_when_there_is_nothing() {
        let (_home, ghostty) = ghostty(&[]);
        assert!(
            ghostty
                .look(None, true)
                .unwrap_err()
                .contains("no settings")
        );
        // The file that Ghostty creates only has comments.
        assert!(look_of("# font-size = 1").unwrap_err().contains("default"));
    }
}
