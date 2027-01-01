use serde::Serialize;

/// Long enough for any real path. Longer text is not a path.
const MAX_LENGTH: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PathKind {
    File,
    Folder,
}

/// Something in the terminal that exists on the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundPath {
    /// As it was written.
    pub candidate: String,
    pub path: String,
    pub kind: PathKind,
    pub can_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderItem {
    pub name: String,
    pub path: String,
    pub kind: PathKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathContent {
    Text {
        text: String,
        truncated: bool,
    },
    Image,
    Folder {
        items: Vec<FolderItem>,
        truncated: bool,
    },
    Unsupported(Unsupported),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Unsupported {
    Binary,
    TooLarge,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenedPath {
    pub path: String,
    pub can_open: bool,
    /// `None` for a folder.
    pub size: Option<u64>,
    pub content: PathContent,
}

/// The rules of paths and programs change with it. As a value, the rules of all
/// of them can be tested on any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    MacOs,
    Linux,
}

impl System {
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Linux
    };

    fn is_windows(self) -> bool {
        self == Self::Windows
    }

    fn separator(self) -> char {
        if self.is_windows() { '\\' } else { '/' }
    }
}

/// Turns the text of a terminal into absolute paths, without touching the disk.
/// Anyone can put text in a terminal, and on Windows just asking about
/// `\\server\share` sends the user's credentials to that server. So network and
/// device paths give `None`.
pub struct Places {
    system: System,
    /// Where relative paths start. The user chose it, so it may be on the network.
    folder: Option<String>,
    home: Option<String>,
}

impl Places {
    pub fn new(system: System, folder: &str, home: Option<&str>) -> Self {
        Self {
            system,
            folder: normalized(system, folder),
            home: home.map(str::to_string),
        }
    }

    /// The path that the text of a terminal means, absolute and without `..`.
    pub fn locate(&self, text: &str) -> Option<String> {
        let address = match strip_prefix_ignoring_case(text, "file:") {
            Some(address) => Some(path_of_address(address)?),
            None => None,
        };
        let text = address.as_deref().unwrap_or(text);
        if self.system.is_windows()
            && let Some(path) = git_bash_path(text)
        {
            return self.resolve(&path, None);
        }
        if let Some(rest) = text.strip_prefix('~')
            && (rest.is_empty() || rest.starts_with(|letter| self.is_separator(letter)))
        {
            return self.resolve(&format!("{}{rest}", self.home.as_ref()?), None);
        }
        self.resolve(text, self.folder.as_deref())
    }

    /// Where a path goes on when `link`, one of its folders or itself, is a link
    /// to `target`. `rest` is what comes after the link.
    pub fn follow(&self, link: &str, target: &str, rest: &str) -> Option<String> {
        let parent = &link[..link.rfind(self.system.separator())? + 1];
        self.resolve(&format!("{target}{rest}"), Some(parent))
    }

    /// The path and the folders that contain it, from the outside in. The ones
    /// that contain the folder of the session are left out: the user chose them.
    pub fn steps<'a>(&self, path: &'a str) -> Vec<&'a str> {
        let Some((root, rest)) = split_root(self.system, path) else {
            return Vec::new();
        };
        let start = path.len() - rest.len();
        debug_assert!(root.len() == start);
        rest.match_indices(self.system.separator())
            .map(|(index, _)| &path[..start + index])
            .chain((!rest.is_empty()).then_some(path))
            .filter(|step| {
                let folder = self.folder.as_deref();
                !folder.is_some_and(|folder| self.is_within(folder, step))
            })
            .collect()
    }

    fn resolve(&self, text: &str, base: Option<&str>) -> Option<String> {
        if text.is_empty() || text.len() > MAX_LENGTH {
            return None;
        }
        let text = if self.system.is_windows() {
            without_verbatim(text.replace('/', "\\"))
        } else if starts_with_two_slashes(text) {
            return None;
        } else {
            text.to_string()
        };
        let path = if split_root(self.system, &text).is_some() {
            text
        } else if starts_with_two_slashes(&text) {
            return None;
        } else if text.starts_with(self.system.separator()) {
            // On Windows, the drive is the current one.
            format!("{}{text}", split_root(self.system, base?)?.0)
        } else {
            format!("{}{}{text}", base?, self.system.separator())
        };
        let path = normalized(self.system, &path)?;
        let is_allowed = !is_network(self.system, &path)
            || (self.folder.as_deref()).is_some_and(|folder| self.is_within(&path, folder));
        is_allowed.then_some(path)
    }

    fn is_separator(&self, letter: char) -> bool {
        letter == '/' || letter == self.system.separator()
    }

    fn is_within(&self, path: &str, folder: &str) -> bool {
        let comparable = |path: &str| {
            if self.system.is_windows() {
                path.to_lowercase()
            } else {
                path.to_string()
            }
        };
        let (path, folder) = (comparable(path), comparable(folder));
        path.strip_prefix(&folder).is_some_and(|rest| {
            let separator = self.system.separator();
            rest.is_empty() || rest.starts_with(separator) || folder.ends_with(separator)
        })
    }
}

fn starts_with_two_slashes(text: &str) -> bool {
    let is_slash = |letter: Option<char>| matches!(letter, Some('/' | '\\'));
    let mut letters = text.chars();
    is_slash(letters.next()) && is_slash(letters.next())
}

fn strip_prefix_ignoring_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let start = text.get(..prefix.len())?;
    start
        .eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// What comes after `file:`. `None` if it is in another computer.
fn path_of_address(address: &str) -> Option<String> {
    let address = address.split(['#', '?']).next()?;
    let path = match address.strip_prefix("//") {
        Some(rest) => {
            let (host, _) = rest.split_once('/')?;
            if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
                return None;
            }
            &rest[host.len()..]
        }
        None => address,
    };
    let path = percent_decoded(path)?;
    // In `file:///C:/folder`, the drive comes after a slash.
    let after_slash = path.strip_prefix('/').filter(|rest| has_drive(rest));
    Some(after_slash.map(str::to_string).unwrap_or(path))
}

/// `None` if the result is not UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let digit = |at: usize| char::from(*bytes.get(at)?).to_digit(16);
        let escaped = (bytes[index] == b'%')
            .then(|| Some(digit(index + 1)? * 16 + digit(index + 2)?))
            .flatten()
            .and_then(|byte| u8::try_from(byte).ok());
        decoded.push(escaped.unwrap_or(bytes[index]));
        index += if escaped.is_some() { 3 } else { 1 };
    }
    String::from_utf8(decoded).ok()
}

fn has_drive(text: &str) -> bool {
    matches!(text.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
}

/// Git Bash writes `C:\Users` as `/c/Users`.
fn git_bash_path(text: &str) -> Option<String> {
    match text.as_bytes() {
        [b'/', letter] | [b'/', letter, b'/', ..] if letter.is_ascii_alphabetic() => {
            Some(format!("{}:/{}", char::from(*letter), &text[2..]))
        }
        _ => None,
    }
}

/// Rust and others write `C:\folder` as `\\?\C:\folder`. Anything else that
/// starts like that stays, to be refused.
fn without_verbatim(path: String) -> String {
    match path.strip_prefix(r"\\?\") {
        Some(rest) if has_drive(rest) => rest.to_string(),
        _ => path,
    }
}

/// Splits `C:\`, `\\server\share\` or `/` from the rest. `None` if the path is
/// not absolute.
fn split_root(system: System, path: &str) -> Option<(String, &str)> {
    if !system.is_windows() {
        return Some(("/".to_string(), path.strip_prefix('/')?));
    }
    if has_drive(path) {
        let rest = path[2..].strip_prefix('\\')?;
        return Some((format!("{}:\\", path[..1].to_ascii_uppercase()), rest));
    }
    let mut parts = path.strip_prefix(r"\\")?.splitn(3, '\\');
    let (server, share) = (parts.next()?, parts.next()?);
    let is_name = |name: &str| !name.is_empty() && name != "." && is_windows_name(name);
    (is_name(server) && is_name(share)).then(|| {
        let root = format!(r"\\{server}\{share}\");
        (root, parts.next().unwrap_or_default())
    })
}

/// Without `.`, `..` and repeated separators. `None` if it is not absolute or if
/// a name in it cannot be of a normal file.
fn normalized(system: System, path: &str) -> Option<String> {
    if path.chars().any(char::is_control) {
        return None;
    }
    let path = if system.is_windows() {
        without_verbatim(path.replace('/', "\\"))
    } else {
        path.to_string()
    };
    let (root, rest) = split_root(system, &path)?;
    let mut names = Vec::new();
    for name in rest.split(system.separator()) {
        match name {
            "" | "." => {}
            ".." => {
                names.pop();
            }
            name if system.is_windows() => {
                // Windows ignores them, so `a.exe.` is `a.exe`.
                let name = name.trim_end_matches(['.', ' ']);
                if !is_windows_name(name) {
                    return None;
                }
                names.push(name);
            }
            name => names.push(name),
        }
    }
    let separator = system.separator().to_string();
    Some(root + &names.join(&separator))
}

/// Leaves out devices, such as `NUL`, and the streams of a file, as in
/// `file.txt:stream`.
fn is_windows_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['<', '>', ':', '"', '|', '?', '*']) && !is_device(name)
}

/// Windows ignores the extension: `NUL.txt` is also a device.
fn is_device(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or(name).trim_end();
    let name = name.to_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"].contains(&name.as_str()) {
        return true;
    }
    let number = name
        .strip_prefix("COM")
        .or_else(|| name.strip_prefix("LPT"));
    number.is_some_and(|number| {
        let mut letters = number.chars();
        matches!(letters.next(), Some('0'..='9' | '¹' | '²' | '³')) && letters.next().is_none()
    })
}

/// Of a path that is already normalized.
fn is_network(system: System, path: &str) -> bool {
    if system.is_windows() {
        return path.starts_with(r"\\");
    }
    // There, just asking about a name makes the system connect to that server.
    const AUTOMATIC: [&str; 3] = ["/net/", "/network/servers/", "/system/volumes/data/net/"];
    let path = path.to_lowercase();
    AUTOMATIC.iter().any(|folder| path.starts_with(folder))
}

/// What runs something, instead of showing it, when opened in its default app.
/// The same everywhere: files move between systems.
const PROGRAMS: &[&str] = &[
    // Windows
    "ade",
    "adp",
    "ahk",
    "appinstaller",
    "application",
    "appref-ms",
    "appx",
    "appxbundle",
    "au3",
    "bat",
    "chm",
    "cmd",
    "com",
    "cpl",
    "diagcab",
    "dll",
    "drv",
    "exe",
    "gadget",
    "hlp",
    "hta",
    "img",
    "inf",
    "ins",
    "iso",
    "isp",
    "job",
    "js",
    "jse",
    "library-ms",
    "lnk",
    "mdb",
    "mde",
    "msc",
    "msh",
    "msh1",
    "msh2",
    "mshxml",
    "msi",
    "msix",
    "msixbundle",
    "msp",
    "mst",
    "ocx",
    "pif",
    "ps1",
    "ps1xml",
    "ps2",
    "psc1",
    "psc2",
    "psd1",
    "psm1",
    "rdp",
    "reg",
    "scf",
    "scr",
    "sct",
    "search-ms",
    "searchconnector-ms",
    "settingcontent-ms",
    "shb",
    "shs",
    "sys",
    "theme",
    "themepack",
    "url",
    "vb",
    "vbe",
    "vbs",
    "vhd",
    "vhdx",
    "website",
    "wll",
    "ws",
    "wsb",
    "wsc",
    "wsf",
    "wsh",
    "xbap",
    "xll",
    // macOS
    "action",
    "app",
    "applescript",
    "command",
    "dmg",
    "dylib",
    "fileloc",
    "inetloc",
    "kext",
    "mobileconfig",
    "mpkg",
    "osax",
    "pkg",
    "prefpane",
    "saver",
    "scpt",
    "scptd",
    "terminal",
    "tool",
    "webloc",
    "workflow",
    // Linux
    "appimage",
    "deb",
    "desktop",
    "flatpak",
    "flatpakref",
    "flatpakrepo",
    "out",
    "rpm",
    "run",
    "snap",
    "so",
    // Any of them
    "apk",
    "bash",
    "bin",
    "cjs",
    "class",
    "csh",
    "elf",
    "fish",
    "jar",
    "jnlp",
    "ksh",
    "lua",
    "mjs",
    "nu",
    "php",
    "pl",
    "py",
    "pyc",
    "pyw",
    "pyz",
    "pyzw",
    "rb",
    "sh",
    "tcl",
    "zsh",
];

/// Folders that macOS opens as programs.
const BUNDLES: &[&str] = &[
    "action", "app", "bundle", "kext", "mpkg", "osax", "pkg", "plugin", "prefpane", "saver",
    "scptd", "workflow",
];

/// Disks that do not know what is a program mark every file as one.
const DOCUMENTS: &[&str] = &[
    "bmp", "c", "cfg", "conf", "cpp", "cs", "css", "csv", "doc", "docx", "epub", "gif", "go", "h",
    "hpp", "htm", "html", "ini", "java", "jpeg", "jpg", "json", "jsonc", "jsonl", "jsx", "kt",
    "less", "lock", "log", "markdown", "md", "mdx", "mov", "mp3", "mp4", "odp", "ods", "odt",
    "pdf", "png", "ppt", "pptx", "rs", "rst", "rtf", "scss", "sql", "svg", "swift", "tiff", "toml",
    "ts", "tsv", "tsx", "txt", "vue", "wav", "webp", "xls", "xlsx", "xml", "yaml", "yml",
];

/// Whether opening it in its default app could run something.
pub fn is_program(system: System, name: &str, kind: PathKind, is_executable: bool) -> bool {
    let name = name.trim_end_matches(['.', ' ']);
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension.trim().to_lowercase());
    // Windows also accepts the ID of a type, as in `a.{3050F4D8-…}`.
    if system.is_windows()
        && (extension.as_deref()).is_some_and(|extension| extension.starts_with('{'))
    {
        return true;
    }
    let is_in = |list: &[&str]| {
        let extension = extension.as_deref();
        extension.is_some_and(|extension| list.contains(&extension))
    };
    match kind {
        PathKind::Folder => system == System::MacOs && is_in(BUNDLES),
        PathKind::File => {
            is_in(PROGRAMS)
                || (is_executable && !is_in(DOCUMENTS))
                // Asked to open `build`, Windows may run the `build.exe` next to it.
                || (system.is_windows() && extension.is_none())
        }
    }
}

/// By its first bytes, because the extension may lie. The ones that the
/// interface can show; SVG is text.
pub fn is_image(start: &[u8]) -> bool {
    start.starts_with(b"\x89PNG\r\n\x1a\n")
        || start.starts_with(b"\xff\xd8\xff")
        || start.starts_with(b"GIF87a")
        || start.starts_with(b"GIF89a")
        || (start.starts_with(b"RIFF") && start.get(8..12) == Some(b"WEBP"))
        || is_bitmap(start)
}

/// A text may also start with `BM`, so it looks at the size of the header too.
fn is_bitmap(start: &[u8]) -> bool {
    start.starts_with(b"BM")
        && start.get(6..10) == Some(&[0; 4])
        && matches!(
            start.get(14..18),
            Some([12 | 40 | 52 | 56 | 64 | 108 | 124, 0, 0, 0])
        )
}

/// `None` if it is not text. With `is_cut`, the last character may be incomplete,
/// and is left out.
pub fn decoded_text(bytes: &[u8], is_cut: bool) -> Option<String> {
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, is_cut, u16::from_le_bytes)?,
        [0xfe, 0xff, rest @ ..] => utf16(rest, is_cut, u16::from_be_bytes)?,
        _ => {
            let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
            match std::str::from_utf8(bytes) {
                Ok(text) => text.to_string(),
                Err(error) if is_cut && error.error_len().is_none() => {
                    String::from_utf8(bytes[..error.valid_up_to()].to_vec()).ok()?
                }
                Err(_) => return None,
            }
        }
    };
    (!text.contains('\0')).then_some(text)
}

fn utf16(bytes: &[u8], is_cut: bool, unit: fn([u8; 2]) -> u16) -> Option<String> {
    let (pairs, extra) = bytes.as_chunks::<2>();
    if !extra.is_empty() && !is_cut {
        return None;
    }
    let mut units: Vec<u16> = pairs.iter().copied().map(unit).collect();
    // The first half of a character.
    if is_cut && matches!(units.last(), Some(0xd800..=0xdbff)) {
        units.pop();
    }
    String::from_utf16(&units).ok()
}

/// Folders first, then by name.
pub fn sort_items(items: &mut [FolderItem]) {
    items.sort_by_cached_key(|item| {
        (
            item.kind != PathKind::Folder,
            item.name.to_lowercase(),
            item.name.clone(),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn windows() -> Places {
        Places::new(System::Windows, "C:/code/app", Some(r"C:\Users\Zoë Doe"))
    }

    fn linux() -> Places {
        Places::new(System::Linux, "/code/app", Some("/home/me"))
    }

    fn assert_located(places: &Places, cases: &[(&str, &str)]) {
        for (text, path) in cases {
            assert_eq!(places.locate(text).as_deref(), Some(*path), "{text}");
        }
    }

    fn assert_refused(places: &Places, texts: &[&str]) {
        for text in texts {
            assert_eq!(places.locate(text), None, "{text}");
        }
    }

    #[test]
    fn locates_paths_on_windows() {
        assert_located(
            &windows(),
            &[
                ("src/main.rs", r"C:\code\app\src\main.rs"),
                (r".\src\\main.rs", r"C:\code\app\src\main.rs"),
                (r"..\other/a b.txt", r"C:\code\other\a b.txt"),
                (r"..\..\..\..\x", r"C:\x"),
                (".", r"C:\code\app"),
                ("d:/Data/ação.md", r"D:\Data\ação.md"),
                (r"C:\", r"C:\"),
                (r"\temp\x", r"C:\temp\x"),
                ("/c/Users/me", r"C:\Users\me"),
                ("/d", r"D:\"),
                ("~", r"C:\Users\Zoë Doe"),
                ("~/x.txt", r"C:\Users\Zoë Doe\x.txt"),
                (r"~\x.txt", r"C:\Users\Zoë Doe\x.txt"),
                ("~me", r"C:\code\app\~me"),
                (r"\\?\C:\x", r"C:\x"),
                ("file:///C:/a%20b/%C3%A3.txt", r"C:\a b\ã.txt"),
                ("FILE://LocalHost/C:/x#L10", r"C:\x"),
                ("file:///c/x", r"C:\x"),
                ("run.exe. .", r"C:\code\app\run.exe"),
                ("console.txt", r"C:\code\app\console.txt"),
                ("com10", r"C:\code\app\com10"),
            ],
        );
    }

    #[test]
    fn locates_paths_on_unix() {
        assert_located(
            &linux(),
            &[
                ("src/main.rs", "/code/app/src/main.rs"),
                ("../a b.txt", "/code/a b.txt"),
                ("/etc//hosts", "/etc/hosts"),
                ("/", "/"),
                ("/c/x", "/c/x"),
                ("~/ação", "/home/me/ação"),
                (r"~\x", r"/code/app/~\x"),
                ("file:///a%20b", "/a b"),
                ("file:/a", "/a"),
                ("file://localhost/100%", "/100%"),
                // Normal names there.
                ("nul", "/code/app/nul"),
                ("main.rs:42", "/code/app/main.rs:42"),
            ],
        );
    }

    #[test]
    fn refuses_network_and_device_paths() {
        let everywhere = [
            "",
            "a\0b",
            "a\nb",
            r"\\server\share\x",
            "//server/share/x",
            r"\/server\share",
            r"/\server/share",
            r"\\?\UNC\server\share",
            r"\\.\pipe\x",
            "file://server/share/x",
            "file:////server/share/x",
            "file://///server/share/x",
            "file:///%5C%5Cserver/share/x",
            "file:%5C%5Cserver/share/x",
            "file:///%2Fserver/share/x",
            "file:///a%00b",
            "file:///%FF",
        ];
        assert_refused(&windows(), &everywhere);
        assert_refused(&linux(), &everywhere);
        assert_refused(
            &windows(),
            &[
                r"\??\C:\x",
                r"\??\UNC\server\share",
                r"\\?\Volume{0}\x",
                r"\\?\GLOBALROOT\Device\x",
                "//./C:/x",
                "//?/UNC/server/share",
                "C:x",
                "C:",
                "file.txt:stream",
                "main.rs:42",
                "NUL",
                "nul.txt",
                "a/con /b",
                r"C:\x\com1.log",
                "LPT³",
                "CONIN$",
                "...",
            ],
        );
        assert_refused(
            &linux(),
            &["/net/server/x", "/Net/server", "../../net/server/x"],
        );
        assert_refused(&linux(), &["a".repeat(MAX_LENGTH + 1).as_str()]);
        let without_home = Places::new(System::Linux, "/code", None);
        assert_refused(&without_home, &["~/x"]);
    }

    #[test]
    fn a_session_on_the_network_reaches_only_its_folder() {
        let places = Places::new(System::Windows, "//Server/share/app", None);
        assert_located(
            &places,
            &[
                ("src/a.rs", r"\\Server\share\app\src\a.rs"),
                (r"\\server\share\app\a.rs", r"\\server\share\app\a.rs"),
                (r"C:\x", r"C:\x"),
            ],
        );
        assert_refused(
            &places,
            &[
                "../other",
                r"\x",
                r"\\server\share\app2",
                r"\\server\share\app\..\x",
                r"\\evil\share\app",
            ],
        );
    }

    #[test]
    fn follows_links_only_to_local_paths() {
        let link = r"C:\code\app\link";
        let follow = |target: &str| windows().follow(link, target, r"\x");
        assert_eq!(follow(r"..\lib").as_deref(), Some(r"C:\code\lib\x"));
        assert_eq!(follow(r"\\?\D:\lib").as_deref(), Some(r"D:\lib\x"));
        for target in [r"\\?\UNC\evil\share", r"\\evil\share", r"\\.\pipe"] {
            assert_eq!(follow(target), None, "{target}");
        }

        let follow = |target: &str, rest: &str| linux().follow("/code/app/link", target, rest);
        assert_eq!(follow("/lib", "").as_deref(), Some("/lib"));
        assert_eq!(follow("lib", "/x").as_deref(), Some("/code/app/lib/x"));
        assert_eq!(follow("/", "/net/evil/x"), None);
    }

    #[test]
    fn checks_every_folder_that_the_user_did_not_choose() {
        let places = linux();
        assert_eq!(
            places.steps("/code/app/a/b"),
            ["/code/app/a", "/code/app/a/b"]
        );
        assert_eq!(places.steps("/code/x"), ["/code/x"]);
        assert_eq!(places.steps("/code/app"), [""; 0]);
        assert_eq!(places.steps("/"), [""; 0]);
        assert_eq!(
            windows().steps(r"C:\Code\app2\a"),
            [r"C:\Code\app2", r"C:\Code\app2\a"]
        );
        let network = Places::new(System::Windows, r"\\server\share\app", None);
        assert_eq!(
            network.steps(r"\\server\share\app\a"),
            [r"\\server\share\app\a"]
        );
    }

    #[test]
    fn knows_what_is_a_program() {
        let systems = [System::Windows, System::MacOs, System::Linux];
        for system in systems {
            let is_program = |name| is_program(system, name, PathKind::File, false);
            for name in [
                "a.exe",
                "A.EXE",
                "a.exe.",
                "a.exe . ",
                "a.txt.bat",
                "a.Ps1",
                "a.lnk",
                "a.js",
                "a.py",
                "a.sh",
                ".sh",
                "a.AppImage",
                "a.appref-ms",
                "a.command",
                "a.desktop",
            ] {
                assert!(is_program(name), "{name}");
            }
            for name in [
                "a.txt",
                "a.exe.txt",
                "a.pdf",
                "a.rs",
                "a.html",
                ".gitignore",
            ] {
                assert!(!is_program(name), "{name}");
            }
        }
        for list in [PROGRAMS, BUNDLES, DOCUMENTS] {
            assert!(list.iter().all(|name| *name == name.to_lowercase()));
        }
        assert!(!PROGRAMS.iter().any(|name| DOCUMENTS.contains(name)));
    }

    #[test]
    fn programs_change_with_the_system() {
        let file = |system, name, executable| is_program(system, name, PathKind::File, executable);
        assert!(file(System::Linux, "build", true));
        assert!(!file(System::Linux, "build", false));
        assert!(!file(System::Linux, "notes.md", true));
        assert!(file(System::Linux, "notes.other", true));
        assert!(file(System::Windows, "build", false));
        let type_id = "a.txt.{3050F4D8-98B5-11CF-BB82-00AA00BDCE0B}";
        assert!(file(System::Windows, type_id, false));

        let folder = |system, name| is_program(system, name, PathKind::Folder, true);
        assert!(folder(System::MacOs, "Notes.APP"));
        assert!(!folder(System::Linux, "Notes.app"));
        assert!(!folder(System::MacOs, "next.js"));
        assert!(!folder(System::Windows, "src"));
        assert!(folder(System::Windows, type_id));
    }

    #[test]
    fn knows_an_image_by_its_first_bytes() {
        let mut bitmap = b"BM\x46\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0".to_vec();
        assert!(is_image(&bitmap));
        bitmap[14] = 41;
        assert!(!is_image(&bitmap));

        assert!(is_image(b"\x89PNG\r\n\x1a\n...."));
        assert!(is_image(b"\xff\xd8\xff\xe0"));
        assert!(is_image(b"GIF87a") && is_image(b"GIF89a"));
        assert!(is_image(b"RIFF\x01\x02\x03\x04WEBPVP8 "));
        for other in [&b""[..], b"BMW is a car maker", b"RIFF....WAVE", b"<svg/>"] {
            assert!(!is_image(other));
        }
    }

    #[test]
    fn decodes_text_and_refuses_the_rest() {
        let whole = |bytes: &[u8]| decoded_text(bytes, false);
        assert_eq!(whole(b"").as_deref(), Some(""));
        assert_eq!(whole("ação".as_bytes()).as_deref(), Some("ação"));
        assert_eq!(whole(b"\xef\xbb\xbfa").as_deref(), Some("a"));
        assert_eq!(whole(b"\xff\xfea\0\xe3\0").as_deref(), Some("aã"));
        assert_eq!(whole(b"\xfe\xff\0a\0\xe3").as_deref(), Some("aã"));
        for binary in [
            &b"a\0b"[..],
            b"a\xffb",
            b"\xc3",
            b"\xff\xfea",
            b"\xff\xfe\0\0",
        ] {
            assert_eq!(whole(binary), None);
        }
    }

    #[test]
    fn cuts_text_between_characters() {
        let cut = |bytes: &[u8]| decoded_text(bytes, true);
        assert_eq!(cut(b"a\xc3").as_deref(), Some("a"));
        assert_eq!(cut(b"a\xf0\x9f\x8c").as_deref(), Some("a"));
        assert_eq!(cut(b"\xff\xfea\0\x3c\xd8").as_deref(), Some("a"));
        assert_eq!(cut(b"\xff\xfea\0\x3c").as_deref(), Some("a"));
        assert_eq!(cut(b"a\xffb"), None);
    }
}
