//! Same limits and name ordering as the live registry. An editor cannot
//! safely present only a prefix, so surface a reason instead of truncating.
use super::{BTreeMap, Entry, Path, PathBuf, validate_name};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};

const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const MAX_FILES: usize = 2048;
const MAX_LINES: usize = 100_000;
const MAX_LINE_BYTES: usize = 8192;
const MAX_DIRECTORY_ENTRIES: usize = 65_536;

#[derive(Default)]
pub(super) struct Limits {
    files: usize,
    bytes: usize,
    lines: usize,
}

impl Limits {
    pub(super) fn check(&mut self, name: &str, data: &[u8]) -> Result<(), String> {
        if data.len() > MAX_FILE_BYTES || data.contains(&0) {
            return Err(format!("{name} exceeds 4 MiB or contains a NUL byte."));
        }
        self.files += 1;
        self.bytes += data.len();
        if self.files > MAX_FILES || self.bytes > MAX_TOTAL_BYTES {
            return Err("Component bar catalogue exceeds 2048 files or 16 MiB.".into());
        }
        for line in data.split(|&v| v == b'\n') {
            self.lines += 1;
            if self.lines > MAX_LINES || line.len() > MAX_LINE_BYTES {
                return Err(format!(
                    "{name} exceeds 8192 bytes per line or 100000 catalogue lines."
                ));
            }
        }
        Ok(())
    }
}

fn describe(path: &Path) -> impl Fn(io::Error) -> String + '_ {
    move |error| format!("{}: {error}", path.display())
}

fn check_kind(path: &Path, info: &Metadata, directory: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(format!(
                "Component bar path uses a junction or link: {}",
                path.display()
            ));
        }
    }
    if info.is_symlink() || (directory && !info.is_dir()) || (!directory && !info.is_file()) {
        return Err(format!(
            "Expected a regular component bar entry without links: {}",
            path.display()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if !directory && info.nlink() != 1 {
            return Err(format!(
                "Component bar file has hard links: {}",
                path.display()
            ));
        }
    }
    Ok(())
}

pub(super) fn aliases(a: &Path, b: &Path) -> Result<bool, String> {
    if a == b {
        return Ok(true);
    }
    if a.try_exists().map_err(describe(a))? && b.try_exists().map_err(describe(b))? {
        return same_file::is_same_file(a, b).map_err(describe(a));
    }
    Ok(false)
}

// Check the parent chain as well as the final directory. Keep an absolute
// name even for a not-yet-created private catalogue.
pub(super) fn directory(path: &Path) -> Result<PathBuf, String> {
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("Invalid component bar directory.".into());
    }
    let full = std::path::absolute(path).map_err(describe(path))?;
    for ancestor in full.ancestors().collect::<Vec<_>>().into_iter().rev() {
        // On macOS, std::env::temp_dir() can start with /var.
        #[cfg(target_os = "macos")]
        if matches!(ancestor.to_str(), Some("/var" | "/tmp")) {
            continue;
        }
        match fs::symlink_metadata(ancestor) {
            Ok(info) => check_kind(ancestor, &info, true)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(describe(ancestor)(error)),
        }
    }
    Ok(full)
}

fn list(path: &Path, mut add: impl FnMut(PathBuf) -> Result<(), String>) -> Result<(), String> {
    let dir = match fs::read_dir(path) {
        Ok(dir) => dir,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(describe(path)(error)),
    };
    for (index, item) in dir.enumerate() {
        if index >= MAX_DIRECTORY_ENTRIES {
            return Err("Component bar directory exceeds 65536 entries.".into());
        }
        add(item.map_err(describe(path))?.path())?;
    }
    Ok(())
}

pub(super) fn child(folder: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    let mut matched = None;
    list(folder, |path| {
        if path
            .file_name()
            .is_some_and(|p| p.eq_ignore_ascii_case(name))
            && matched.replace(path).is_some()
        {
            return Err(format!("Ambiguous component bar entry: {name}."));
        }
        Ok(())
    })?;
    Ok(matched)
}

fn open(path: &Path) -> Result<File, String> {
    let fail = describe(path);
    let meta = path.symlink_metadata().map_err(&fail)?;
    check_kind(path, &meta, false)?;
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).map_err(&fail)?;
    let info = file.metadata().map_err(fail)?;
    check_kind(path, &info, false)?;
    if info.len() > MAX_FILE_BYTES as u64 {
        return Err(format!("{} exceeds 4 MiB.", path.display()));
    }
    Ok(file)
}

fn contents(file: &File, path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(describe(path))?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(format!("{} exceeds 4 MiB.", path.display()));
    }
    Ok(bytes)
}

pub(super) fn read(path: &Path) -> Result<Vec<u8>, String> {
    contents(&open(path)?, path)
}

#[derive(Default)]
pub(super) struct Identities {
    limits: Limits,
    // Unix rejects all hard links by link count. On Windows, compare open
    // file identities across both roots to detect installed aliases.
    #[cfg(not(unix))]
    seen: std::collections::HashSet<same_file::Handle>,
}

impl Identities {
    pub(super) fn catalogue(
        &mut self,
        folder: &Path,
        installed: bool,
    ) -> Result<Vec<Entry>, String> {
        let mut names = BTreeMap::new();
        list(folder, |path| {
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("tcr"))
            {
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("Non-Unicode .tcr filename.")?;
                let name = validate_name(name)?;
                if names.len() >= MAX_FILES || names.insert(name.to_lowercase(), name).is_some() {
                    return Err("More than 2048 registrations or duplicate .tcr filenames in one directory.".into());
                }
            }
            Ok(())
        })?;
        let mut entries = Vec::with_capacity(names.len());
        self.limits = Limits::default();
        for name in names.into_values() {
            let path = folder.join(&name);
            let file = open(&path)?;
            let bytes = contents(&file, &path)?;
            #[cfg(not(unix))]
            if !self
                .seen
                .insert(same_file::Handle::from_file(file).map_err(describe(&path))?)
            {
                return Err(format!(
                    "Component bar file {name} aliases another registration."
                ));
            }
            self.limits.check(&name, &bytes)?;
            entries.push(Entry {
                name,
                installed,
                bytes,
            });
        }
        Ok(entries)
    }
}
