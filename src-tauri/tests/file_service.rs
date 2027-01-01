use std::{fs, path::Path};

use boughs_lib::{
    domain::file::{OpenedPath, PathContent, PathKind, Unsupported},
    error::AppError,
    services::file_service::{FileService, IMAGE_LIMIT, MAX_CANDIDATES, MAX_ITEMS, TEXT_LIMIT},
};
use tempfile::TempDir;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

/// The folder of a session, inside a home that is also temporary.
struct Fixture {
    home: TempDir,
    folder: String,
    service: FileService,
}

impl Fixture {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        let folder = home.path().join("código do app");
        fs::create_dir(&folder).unwrap();
        Self {
            folder: text(&folder),
            service: FileService::new(Some(home.path().to_path_buf())),
            home,
        }
    }

    fn path(&self, name: &str) -> String {
        text(&Path::new(&self.folder).join(name))
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) -> String {
        fs::write(self.path(name), content).unwrap();
        self.path(name)
    }

    /// Path, kind and whether it can be opened, of one candidate.
    async fn find(&self, candidate: &str) -> Option<(String, PathKind, bool)> {
        let candidates = vec![candidate.to_string()];
        let found = self.service.find(&self.folder, candidates).await.unwrap();
        let found = found.into_iter().next()?;
        assert_eq!(found.candidate, candidate);
        Some((found.path, found.kind, found.can_open))
    }

    async fn read(&self, path: &str) -> Result<OpenedPath, AppError> {
        self.service.read(&self.folder, path.to_string()).await
    }

    async fn content(&self, path: &str) -> PathContent {
        self.read(path).await.unwrap().content
    }

    async fn image(&self, path: &str) -> Result<Vec<u8>, AppError> {
        let path = path.to_string();
        self.service.read_image(&self.folder, path).await
    }

    async fn to_open(&self, path: &str) -> Result<String, AppError> {
        let path = path.to_string();
        self.service.path_to_open(&self.folder, path).await
    }

    async fn to_reveal(&self, path: &str) -> Result<String, AppError> {
        let path = path.to_string();
        self.service.path_to_reveal(&self.folder, path).await
    }

    /// Nothing may be done with it.
    async fn assert_refused(&self, path: &str) {
        assert_eq!(self.find(path).await, None, "{path}");
        let refused = |error| matches!(error, AppError::PathRefused(_));
        assert!(refused(self.read(path).await.unwrap_err()), "{path}");
        assert!(refused(self.image(path).await.unwrap_err()), "{path}");
        assert!(refused(self.to_open(path).await.unwrap_err()), "{path}");
        assert!(refused(self.to_reveal(path).await.unwrap_err()), "{path}");
    }
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

fn whole(text: &str) -> PathContent {
    PathContent::Text {
        text: text.to_string(),
        truncated: false,
    }
}

#[tokio::test]
async fn finds_what_exists_however_it_is_written() {
    let fixture = Fixture::new();
    let path = fixture.write("ação um.txt", "");
    fs::create_dir(fixture.path("src")).unwrap();
    let file = Some((path.clone(), PathKind::File, true));

    let slashes = path.replace('\\', "/");
    let address = slashes.replace(' ', "%20").replace('ç', "%C3%A7");
    let address = format!("file:///{}", address.trim_start_matches('/'));
    for candidate in [
        "ação um.txt",
        "./src/../ação um.txt",
        "../código do app/ação um.txt",
        "~/código do app/ação um.txt",
        &path,
        &slashes,
        &address,
        &address.replace("file:///", "file://localhost/"),
    ] {
        assert_eq!(fixture.find(candidate).await, file, "{candidate}");
    }
    assert_eq!(
        fixture.find("src/").await,
        Some((fixture.path("src"), PathKind::Folder, true))
    );
    assert_eq!(
        fixture.find("~").await,
        Some((text(fixture.home.path()), PathKind::Folder, true))
    );
    for missing in ["other.txt", "ação um.txt/x", "ação um.txt:42", "~/x", ""] {
        assert_eq!(fixture.find(missing).await, None, "{missing}");
    }
}

#[cfg(windows)]
#[tokio::test]
async fn finds_paths_as_git_bash_writes_them() {
    let fixture = Fixture::new();
    let path = fixture.write("a.txt", "");
    let (drive, rest) = path.split_once(':').unwrap();
    let written = format!("/{}{}", drive.to_lowercase(), rest.replace('\\', "/"));
    let found = fixture.find(&written).await.unwrap();
    assert_eq!(found.0, path);
    let verbatim = format!(r"\\?\{path}");
    assert_eq!(fixture.find(&verbatim).await.unwrap().0, path);
}

#[tokio::test]
async fn keeps_the_order_and_ignores_too_many_candidates() {
    let fixture = Fixture::new();
    fixture.write("a", "");
    fixture.write("b", "");
    let mut candidates = vec!["missing".to_string(); MAX_CANDIDATES - 2];
    candidates.extend(["b", "a", "a"].map(str::to_string));
    let found = fixture.service.find(&fixture.folder, candidates).await;
    let found: Vec<_> = (found.unwrap().into_iter())
        .map(|found| found.candidate)
        .collect();
    assert_eq!(found, ["b", "a"]);
}

#[tokio::test]
async fn refuses_network_and_device_paths() {
    let fixture = Fixture::new();
    for path in [
        r"\\server.invalid\share\x",
        "//server.invalid/share/x",
        r"\/server.invalid/share",
        r"\\?\UNC\server.invalid\share",
        r"\\.\PhysicalDrive0",
        "file://server.invalid/share/x",
        "file:////server.invalid/share/x",
    ] {
        fixture.assert_refused(path).await;
    }
    if cfg!(windows) {
        fixture.write("a.txt", "");
        for path in ["NUL", "sub/con.txt", "a.txt:stream", r"\??\C:\"] {
            fixture.assert_refused(path).await;
        }
    } else {
        fixture.assert_refused("/dev/null").await;
        fixture.assert_refused("/net/server.invalid/x").await;
    }
}

#[tokio::test]
async fn does_not_open_programs_but_reads_and_shows_them() {
    let fixture = Fixture::new();
    for name in ["run.exe", "Run2.BAT", "tool.py", "index.js", "x.sh"] {
        let path = fixture.write(name, "code");
        let program = Some((path.clone(), PathKind::File, false));
        assert_eq!(fixture.find(name).await, program);
        let opened = fixture.read(&path).await.unwrap();
        assert!(!opened.can_open);
        assert_eq!(opened.content, whole("code"));
        let refused = fixture.to_open(&path).await.unwrap_err();
        assert!(matches!(refused, AppError::ProgramRefused(refused) if refused == path));
        assert_eq!(fixture.to_reveal(&path).await.unwrap(), path);
    }
    if cfg!(windows) {
        for written in ["run.exe.", "run.exe ", "run.exe. ."] {
            let result = fixture.to_open(written).await;
            assert!(matches!(result, Err(AppError::ProgramRefused(_))));
        }
    }

    let notes = fixture.write("notes.md", "");
    assert_eq!(fixture.to_open("notes.md").await.unwrap(), notes);
    assert_eq!(fixture.to_open(".").await.unwrap(), fixture.folder);

    fs::create_dir(fixture.path("Some.app")).unwrap();
    let can_open = fixture.find("Some.app").await.unwrap().2;
    assert_eq!(can_open, !cfg!(target_os = "macos"));
}

#[tokio::test]
async fn tells_when_a_path_is_gone() {
    let fixture = Fixture::new();
    let gone = |error| matches!(error, AppError::PathMissing(_));
    assert!(gone(fixture.read("x.txt").await.unwrap_err()));
    assert!(gone(fixture.image("x.png").await.unwrap_err()));
    assert!(gone(fixture.to_open("x.txt").await.unwrap_err()));
    assert!(gone(fixture.to_reveal("x/y").await.unwrap_err()));
}

#[tokio::test]
async fn reads_text_and_knows_what_is_not() {
    let fixture = Fixture::new();
    let path = fixture.write("a.txt", "olá\n");
    let opened = fixture.read(&path).await.unwrap();
    assert_eq!((opened.path, opened.size), (path, Some(5)));
    assert_eq!(opened.content, whole("olá\n"));

    fixture.write("bom.txt", b"\xef\xbb\xbfa");
    assert_eq!(fixture.content("bom.txt").await, whole("a"));
    fixture.write("wide.txt", b"\xff\xfea\0\xe3\0");
    assert_eq!(fixture.content("wide.txt").await, whole("aã"));
    fixture.write("empty", "");
    assert_eq!(fixture.content("empty").await, whole(""));
    fixture.write("icon.svg", "<svg/>");
    assert_eq!(fixture.content("icon.svg").await, whole("<svg/>"));

    let binary = PathContent::Unsupported(Unsupported::Binary);
    fixture.write("zeros.txt", b"a\0b");
    fixture.write("latin.txt", b"a\xe3b");
    assert_eq!(fixture.content("zeros.txt").await, binary);
    assert_eq!(fixture.content("latin.txt").await, binary);
}

#[tokio::test]
async fn cuts_long_text_between_characters() {
    let fixture = Fixture::new();
    fixture.write("exact.txt", "a".repeat(TEXT_LIMIT));
    assert_eq!(
        fixture.content("exact.txt").await,
        whole(&"a".repeat(TEXT_LIMIT))
    );

    // The limit falls in the middle of a character.
    let long = format!("a{}", "ã".repeat(TEXT_LIMIT));
    fixture.write("long.txt", &long);
    let opened = fixture.read("long.txt").await.unwrap();
    assert_eq!(opened.size, Some(long.len() as u64));
    let PathContent::Text { text, truncated } = opened.content else {
        panic!("not text");
    };
    assert!(truncated);
    assert_eq!(text.len(), TEXT_LIMIT - 1);
    assert!(long.starts_with(&text));
}

#[tokio::test]
async fn knows_images_by_their_content() {
    let fixture = Fixture::new();
    fixture.write("picture.txt", PNG);
    assert_eq!(fixture.content("picture.txt").await, PathContent::Image);
    assert_eq!(fixture.image("picture.txt").await.unwrap(), PNG);

    fixture.write("secret.png", "text");
    assert_eq!(fixture.content("secret.png").await, whole("text"));
    for other in ["secret.png", "."] {
        let result = fixture.image(other).await;
        assert!(matches!(result, Err(AppError::NotAnImage(_))), "{other}");
    }

    let large = fixture.write("large.png", PNG);
    let file = fs::File::options().write(true).open(large).unwrap();
    file.set_len(IMAGE_LIMIT as u64 + 1).unwrap();
    assert_eq!(
        fixture.content("large.png").await,
        PathContent::Unsupported(Unsupported::TooLarge)
    );
    let result = fixture.image("large.png").await;
    assert!(matches!(result, Err(AppError::NotAnImage(_))));
}

#[tokio::test]
async fn lists_folders_first_and_then_by_name() {
    let fixture = Fixture::new();
    for name in ["b.txt", "A.txt", "c.txt"] {
        fixture.write(name, "");
    }
    for name in ["zeta", "Alfa"] {
        fs::create_dir(fixture.path(name)).unwrap();
    }
    let opened = fixture.read(&fixture.folder).await.unwrap();
    assert_eq!((opened.size, opened.can_open), (None, true));
    let PathContent::Folder { items, truncated } = opened.content else {
        panic!("not a folder");
    };
    assert!(!truncated);
    let names: Vec<_> = items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["Alfa", "zeta", "A.txt", "b.txt", "c.txt"]);
    assert_eq!(items[0].kind, PathKind::Folder);
    assert_eq!(items[2].path, fixture.path("A.txt"));
}

#[tokio::test]
async fn cuts_long_folders() {
    let fixture = Fixture::new();
    for index in 0..=MAX_ITEMS {
        fixture.write(&format!("{index:05}"), "");
    }
    let PathContent::Folder { items, truncated } = fixture.content(".").await else {
        panic!("not a folder");
    };
    assert!(truncated);
    assert_eq!(items.len(), MAX_ITEMS);
    assert_eq!(items[0].name, "00000");
}

#[cfg(windows)]
#[tokio::test]
async fn follows_junctions() {
    let fixture = Fixture::new();
    fs::create_dir(fixture.path("real")).unwrap();
    fixture.write("real/a.txt", "a");
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J", "link", "real"])
        .current_dir(&fixture.folder)
        .stdout(std::process::Stdio::null())
        .status();
    assert!(status.unwrap().success());
    let found = fixture.find("link/a.txt").await.unwrap();
    assert_eq!(found.0, fixture.path(r"link\a.txt"));
    let opened = fixture.to_open("link/a.txt").await.unwrap();
    assert_eq!(opened, fixture.path(r"real\a.txt"));
}

#[cfg(windows)]
#[tokio::test]
async fn does_not_follow_links_to_the_network() {
    use std::os::windows::fs::symlink_dir;

    let fixture = Fixture::new();
    let link = fixture.path("link");
    // Without developer mode, only administrators can create links.
    if symlink_dir(r"\\server.invalid\share", &link).is_err() {
        eprintln!("skipped: this user cannot create links");
        return;
    }
    fixture.assert_refused("link").await;
    fixture.assert_refused("link/a.txt").await;
    let PathContent::Folder { items, .. } = fixture.content(".").await else {
        panic!("not a folder");
    };
    assert_eq!(items, []);
}

#[cfg(unix)]
mod unix {
    use std::{
        ffi::CString,
        os::unix::fs::{PermissionsExt, symlink},
        time::Duration,
    };

    use super::*;

    #[tokio::test]
    async fn follows_links() {
        let fixture = Fixture::new();
        fs::create_dir(fixture.path("real")).unwrap();
        fixture.write("real/a.txt", "a");
        symlink("real", fixture.path("folder")).unwrap();
        symlink("folder/a.txt", fixture.path("file")).unwrap();
        let link = Some((fixture.path("file"), PathKind::File, true));
        assert_eq!(fixture.find("file").await, link);
        assert_eq!(fixture.content("file").await, whole("a"));
        let opened = fixture.to_open("file").await.unwrap();
        assert_eq!(opened, fixture.path("real/a.txt"));

        let PathContent::Folder { items, .. } = fixture.content(".").await else {
            panic!("not a folder");
        };
        let kinds: Vec<_> = (items.iter())
            .map(|item| (item.name.as_str(), item.kind))
            .collect();
        assert_eq!(
            kinds,
            [
                ("folder", PathKind::Folder),
                ("real", PathKind::Folder),
                ("file", PathKind::File)
            ]
        );
    }

    #[tokio::test]
    async fn a_link_does_not_hide_a_program_or_the_network() {
        let fixture = Fixture::new();
        fixture.write("run.sh", "");
        fixture.write("notes.txt", "");
        symlink("run.sh", fixture.path("safe.txt")).unwrap();
        symlink("notes.txt", fixture.path("named.sh")).unwrap();
        for name in ["safe.txt", "named.sh"] {
            assert!(!fixture.find(name).await.unwrap().2);
            let result = fixture.to_open(name).await;
            assert!(matches!(result, Err(AppError::ProgramRefused(_))));
        }

        symlink("/net/server.invalid", fixture.path("network")).unwrap();
        symlink("/", fixture.path("root")).unwrap();
        symlink("circle", fixture.path("circle")).unwrap();
        fixture.assert_refused("network/x").await;
        fixture.assert_refused("root/net/server.invalid/x").await;
        fixture.assert_refused("circle").await;
    }

    #[tokio::test]
    async fn an_executable_file_is_a_program_unless_it_is_a_document() {
        let fixture = Fixture::new();
        for (name, can_open) in [("build", false), ("notes.md", true)] {
            let path = fixture.write(name, "");
            assert!(fixture.find(name).await.unwrap().2);
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(fixture.find(name).await.unwrap().2, can_open);
        }
    }

    #[tokio::test]
    async fn does_not_wait_for_a_pipe() {
        let fixture = Fixture::new();
        let path = CString::new(fixture.path("pipe")).unwrap();
        // SAFETY: the path is a valid C string during the call.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        tokio::time::timeout(Duration::from_secs(5), fixture.assert_refused("pipe"))
            .await
            .unwrap();
    }
}
