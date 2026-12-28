use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read},
    path::Path,
};

/// What a path is, after following links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    File {
        is_executable: bool,
    },
    Folder,
    /// Pipes, sockets and devices.
    Other,
}

/// What is inside a folder, without following links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    File,
    Folder,
    Link,
    Other,
}

pub struct FileStart {
    pub bytes: Vec<u8>,
    /// Of the whole file.
    pub size: u64,
}

/// Where a link leads, as it is written in it. `None` if it is not a link. Does
/// not touch what is on the other side. Blocks.
pub fn link_target(path: &str) -> io::Result<Option<String>> {
    if !fs::symlink_metadata(path)?.is_symlink() {
        return Ok(None);
    }
    let target = fs::read_link(path)?;
    let target = target.to_str().ok_or(io::ErrorKind::InvalidData)?;
    // On Windows, a disk mounted in a folder looks like a link.
    if cfg!(windows) && target.starts_with(r"\\?\Volume{") {
        return Ok(None);
    }
    Ok(Some(target.to_string()))
}

/// Follows links. Blocks.
pub fn entry(path: &str) -> io::Result<Entry> {
    let metadata = fs::metadata(path)?;
    Ok(if metadata.is_dir() {
        Entry::Folder
    } else if metadata.is_file() {
        Entry::File {
            is_executable: is_executable(&metadata),
        }
    } else {
        Entry::Other
    })
}

#[cfg(unix)]
fn is_executable(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

/// Windows only looks at the extension.
#[cfg(not(unix))]
fn is_executable(_: &fs::Metadata) -> bool {
    false
}

/// At most `limit` bytes of a file. Blocks.
pub fn read_start(path: &str, limit: u64) -> io::Result<FileStart> {
    let file = open(Path::new(path))?;
    let metadata = file.metadata()?;
    // It may have changed since someone looked.
    if !metadata.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    // Not by its size, which is zero in some files of the system.
    file.take(limit).read_to_end(&mut bytes)?;
    Ok(FileStart {
        size: metadata.len().max(bytes.len() as u64),
        bytes,
    })
}

fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Otherwise, opening a pipe waits for someone to write to it.
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY);
    }
    options.open(path)
}

/// The first `limit` items, in the order of the disk, and whether there are
/// more. Leaves out names that are not Unicode. Blocks.
pub fn list(folder: &str, limit: usize) -> io::Result<(Vec<(String, ItemKind)>, bool)> {
    let mut entries = fs::read_dir(folder)?;
    let items = entries
        .by_ref()
        .take(limit)
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let kind = entry.file_type().ok()?;
            let kind = if kind.is_symlink() {
                ItemKind::Link
            } else if kind.is_dir() {
                ItemKind::Folder
            } else if kind.is_file() {
                ItemKind::File
            } else {
                ItemKind::Other
            };
            Some((name, kind))
        })
        .collect();
    Ok((items, entries.next().is_some()))
}
