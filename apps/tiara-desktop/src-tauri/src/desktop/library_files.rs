//! The native picker authorizes either selected files or the contents of a library or job directory.
use std::{
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

/// Resolve relative references one component at a time. Never follow a link
/// from the selected root into an unrelated directory or a Windows network share.
pub(super) fn relative_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let invalid = || format!("Unsafe relative path: {relative}");
    let mut path = root.to_path_buf();
    if relative.is_empty() || relative.contains([':', '\\']) || relative.ends_with('/') {
        return Err(invalid());
    }
    for component in Path::new(relative).components() {
        let Component::Normal(name) = component else {
            return Err(invalid());
        };
        path.push(name);
        let info = fs::symlink_metadata(&path).map_err(|why| format!("{relative}: {why}"))?;
        if info.is_symlink() {
            return Err(invalid());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(invalid());
            }
        }
    }
    let path = path
        .canonicalize()
        .map_err(|why| format!("{relative}: {why}"))?;
    if !path.starts_with(root) {
        return Err(invalid());
    }
    Ok(path)
}

pub(super) fn read(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let failed = |why| format!("{name}: {why}");
    let meta = path.metadata().map_err(failed)?;
    if !meta.is_file() {
        return Err(format!("{name} is not a regular file."));
    }
    let oversized = || format!("{name} exceeds the {} MiB limit.", limit / (1024 * 1024));
    if meta.len() > limit as u64 {
        return Err(oversized());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(limit as u64 + 1).read_to_end(&mut bytes))
        .map_err(failed)?;
    if bytes.len() > limit {
        return Err(oversized());
    }
    Ok(bytes)
}
