use std::{
    env, fs,
    io::{Error, ErrorKind, Read, Result},
    path::{Path, PathBuf},
};

/// Space used by a folder, in bytes. Leaves out what cannot be read, and does
/// not follow links. Blocks.
pub fn folder_size(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
        .map(|(path, metadata)| {
            if metadata.is_dir() {
                folder_size(&path)
            } else {
                size_on_disk(&metadata)
            }
        })
        .sum()
}

#[cfg(unix)]
fn size_on_disk(metadata: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    // The unit of `blocks` does not depend on the disk.
    metadata.blocks() * 512
}

#[cfg(not(unix))]
fn size_on_disk(metadata: &fs::Metadata) -> u64 {
    metadata.len()
}

/// The text of a file of up to `limit` bytes. Blocks.
pub fn read_text(path: &Path, limit: u64) -> Result<String> {
    // Opening something else, such as a pipe, could wait forever.
    if !fs::metadata(path)?.is_file() {
        return Err(Error::new(ErrorKind::InvalidInput, "it is not a file"));
    }
    let mut content = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut content)?;
    if content.len() as u64 > limit {
        return Err(Error::new(ErrorKind::FileTooLarge, "the file is too big"));
    }
    let text = String::from_utf8(content)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "the file is not text"))?;
    // Some editors on Windows add this mark at the start.
    Ok(match text.strip_prefix('\u{feff}') {
        Some(text) => text.to_string(),
        None => text,
    })
}

/// The folder in a variable of the environment, such as `XDG_CONFIG_HOME`.
pub fn folder_in(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
}

/// A path as people write it, with `~` for the user's folder.
pub fn expand_home(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_small_text_files() {
        let dir = tempfile::TempDir::new().unwrap();
        let file = dir.path().join("file");
        fs::write(&file, "\u{feff}text").unwrap();
        assert_eq!(read_text(&file, 7).unwrap(), "text");
        assert_eq!(
            read_text(&file, 6).unwrap_err().kind(),
            ErrorKind::FileTooLarge
        );
        fs::write(&file, [0xff, 0xfe]).unwrap();
        assert_eq!(
            read_text(&file, 7).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
        assert!(read_text(dir.path(), 7).is_err());
    }
}
