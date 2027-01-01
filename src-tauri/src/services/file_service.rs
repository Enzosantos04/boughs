use std::{io, path::PathBuf};

use crate::{
    domain::file::{
        FolderItem, FoundPath, OpenedPath, PathContent, PathKind, Places, System, Unsupported,
        decoded_text, is_image, is_program, sort_items,
    },
    error::AppError,
    infra::files::{self, Entry, ItemKind},
    services::blocking,
};

/// More than what fits in a screen of the terminal.
pub const MAX_CANDIDATES: usize = 200;
/// Enough to read. More would make the interface slow.
pub const TEXT_LIMIT: usize = 512 * 1024;
pub const IMAGE_LIMIT: usize = 20 * 1024 * 1024;
pub const MAX_ITEMS: usize = 1000;
/// To put them in order, all of them must be read first.
const MAX_LISTED: usize = 10_000;
/// Like the systems do. Links may go around in circles.
const MAX_LINKS: usize = 40;

/// The files that the terminal of a session mentions. The text of a terminal may
/// come from anywhere, so each request checks its path again.
pub struct FileService {
    home: Option<String>,
}

impl FileService {
    pub fn new(home: Option<PathBuf>) -> Self {
        Self {
            home: home.and_then(|home| home.into_os_string().into_string().ok()),
        }
    }

    /// The candidates that exist. `folder` is the one of the session.
    pub async fn find(
        &self,
        folder: &str,
        candidates: Vec<String>,
    ) -> Result<Vec<FoundPath>, AppError> {
        let places = self.places(folder);
        blocking(move || {
            Ok(candidates
                .into_iter()
                .take(MAX_CANDIDATES)
                .filter_map(|candidate| {
                    let target = Target::locate(&places, &candidate).ok()?;
                    Some(FoundPath {
                        candidate,
                        can_open: target.can_open(),
                        path: target.path,
                        kind: target.kind,
                    })
                })
                .collect())
        })
        .await
    }

    pub async fn read(&self, folder: &str, path: String) -> Result<OpenedPath, AppError> {
        let places = self.places(folder);
        blocking(move || {
            let target = Target::locate(&places, &path)?;
            let (size, content) = match target.kind {
                PathKind::Folder => (None, read_folder(&places, &target)?),
                PathKind::File => {
                    let (size, content) = read_file(&target)?;
                    (Some(size), content)
                }
            };
            Ok(OpenedPath {
                can_open: target.can_open(),
                path: target.path,
                size,
                content,
            })
        })
        .await
    }

    /// The bytes of an image, and of nothing else.
    pub async fn read_image(&self, folder: &str, path: String) -> Result<Vec<u8>, AppError> {
        let places = self.places(folder);
        blocking(move || {
            let target = Target::locate(&places, &path)?;
            let not_an_image = || AppError::NotAnImage(target.path.clone());
            if target.kind != PathKind::File {
                return Err(not_an_image());
            }
            // Not all of it yet: it may be a large file of another type.
            if !is_image(&target.read(SIGNATURE)?.bytes) {
                return Err(not_an_image());
            }
            let bytes = target.read(IMAGE_LIMIT + 1)?.bytes;
            if bytes.len() > IMAGE_LIMIT || !is_image(&bytes) {
                return Err(not_an_image());
            }
            Ok(bytes)
        })
        .await
    }

    /// The path to give to the default app. Links are already followed, so that
    /// what opens is what was checked.
    pub async fn path_to_open(&self, folder: &str, path: String) -> Result<String, AppError> {
        let places = self.places(folder);
        blocking(move || {
            let target = Target::locate(&places, &path)?;
            if target.can_open() {
                Ok(target.real_path)
            } else {
                Err(AppError::ProgramRefused(target.path))
            }
        })
        .await
    }

    /// The path to show in its folder. May be a program, because nothing runs.
    pub async fn path_to_reveal(&self, folder: &str, path: String) -> Result<String, AppError> {
        let places = self.places(folder);
        blocking(move || Ok(Target::locate(&places, &path)?.path)).await
    }

    fn places(&self, folder: &str) -> Places {
        Places::new(System::CURRENT, folder, self.home.as_deref())
    }
}

/// Enough to know if it is an image.
const SIGNATURE: usize = 32;

/// Something that exists and may be read.
struct Target {
    /// What the user sees.
    path: String,
    /// After following every link.
    real_path: String,
    kind: PathKind,
    is_executable: bool,
}

impl Target {
    fn locate(places: &Places, text: &str) -> Result<Self, AppError> {
        let refused = || AppError::PathRefused(text.to_string());
        let path = places.locate(text).ok_or_else(refused)?;
        let real_path = follow_links(places, &path)?;
        let entry = files::entry(&real_path).map_err(|error| unreadable(&path, &error))?;
        let (kind, is_executable) = match entry {
            Entry::File { is_executable } => (PathKind::File, is_executable),
            Entry::Folder => (PathKind::Folder, false),
            Entry::Other => return Err(refused()),
        };
        Ok(Self {
            path,
            real_path,
            kind,
            is_executable,
        })
    }

    /// Both names count: a link may hide a program.
    fn can_open(&self) -> bool {
        ![&self.path, &self.real_path].iter().any(|path| {
            let name = path.rsplit(std::path::MAIN_SEPARATOR).next();
            is_program(
                System::CURRENT,
                name.unwrap_or_default(),
                self.kind,
                self.is_executable,
            )
        })
    }

    fn read(&self, limit: usize) -> Result<files::FileStart, AppError> {
        files::read_start(&self.real_path, limit as u64)
            .map_err(|error| unreadable(&self.path, &error))
    }
}

/// One link at a time, because the system would follow one to the network
/// without asking.
fn follow_links(places: &Places, path: &str) -> Result<String, AppError> {
    let mut current = path.to_string();
    for _ in 0..=MAX_LINKS {
        let Some(next) = follow_first_link(places, path, &current)? else {
            return Ok(current);
        };
        current = next;
    }
    Err(AppError::PathRefused(path.to_string()))
}

/// `None` if there are no more links.
fn follow_first_link(
    places: &Places,
    path: &str,
    current: &str,
) -> Result<Option<String>, AppError> {
    for step in places.steps(current) {
        let target = files::link_target(step).map_err(|error| unreadable(path, &error))?;
        if let Some(target) = target {
            let next = places.follow(step, &target, &current[step.len()..]);
            return next
                .map(Some)
                .ok_or_else(|| AppError::PathRefused(path.to_string()));
        }
    }
    Ok(None)
}

fn unreadable(path: &str, error: &io::Error) -> AppError {
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {
            AppError::PathMissing(path.to_string())
        }
        _ => AppError::PathUnreadable(error.to_string()),
    }
}

fn read_file(target: &Target) -> Result<(u64, PathContent), AppError> {
    // One more byte tells if there is more.
    let mut start = target.read(TEXT_LIMIT + 1)?;
    let content = if is_image(&start.bytes) {
        if start.size > IMAGE_LIMIT as u64 {
            PathContent::Unsupported(Unsupported::TooLarge)
        } else {
            PathContent::Image
        }
    } else {
        let truncated = start.bytes.len() > TEXT_LIMIT;
        start.bytes.truncate(TEXT_LIMIT);
        match decoded_text(&start.bytes, truncated) {
            Some(text) => PathContent::Text { text, truncated },
            None => PathContent::Unsupported(Unsupported::Binary),
        }
    };
    Ok((start.size, content))
}

/// Leaves out what could not be opened from the list.
fn read_folder(places: &Places, target: &Target) -> Result<PathContent, AppError> {
    let (found, has_more) = files::list(&target.real_path, MAX_LISTED)
        .map_err(|error| unreadable(&target.path, &error))?;
    let folder = target.path.trim_end_matches(std::path::MAIN_SEPARATOR);
    let mut items: Vec<_> = found
        .into_iter()
        .filter_map(|(name, kind)| {
            let path = format!("{folder}{}{name}", std::path::MAIN_SEPARATOR);
            // Some names are not valid for everyone, such as `NUL` on Windows.
            if places.locate(&path).as_ref() != Some(&path) {
                return None;
            }
            let kind = match kind {
                ItemKind::File => PathKind::File,
                ItemKind::Folder => PathKind::Folder,
                ItemKind::Link => Target::locate(places, &path).ok()?.kind,
                ItemKind::Other => return None,
            };
            Some(FolderItem { name, path, kind })
        })
        .collect();
    sort_items(&mut items);
    let truncated = has_more || items.len() > MAX_ITEMS;
    items.truncate(MAX_ITEMS);
    Ok(PathContent::Folder { items, truncated })
}
