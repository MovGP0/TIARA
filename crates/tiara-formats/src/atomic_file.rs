//! Replace a file only after its complete new contents have been written.

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SAVE: AtomicU64 = AtomicU64::new(0);

/// Write in a temporary folder on the destination volume, then rename.
/// A failed write or rename keeps the previous destination intact.
///
/// # Errors
/// Returns the filesystem error from creating, writing or replacing the file.
pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let folder = parent.join(".temp");
    std::fs::create_dir_all(&folder)?;
    let sequence = NEXT_SAVE.fetch_add(1, Ordering::Relaxed);
    let temporary = folder.join(format!("tiara-save-{}-{sequence}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    let _ = std::fs::remove_file(&temporary);
    // Keep the shared folder: another save can be between creating it and
    // opening its own temporary file. Removing it here creates a race.
    result
}
