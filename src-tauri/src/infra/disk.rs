use std::{fs, path::Path};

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
