//! Discovery and bounded include handling for the active component bar.

use super::{Group, REGISTRY_FILE, Registry, keys, map_button, map_group, tcr};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_DIRECTORY_ENTRIES: usize = 65_536;
const MAX_FILES: usize = 2048;
const MAX_DEPTH: usize = 32;
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024;
const MAX_LINES: usize = 100_000;
const MAX_LINE_BYTES: usize = 8192;

impl Registry {
    /// Load the live component bar from installation and user catalogue roots.
    /// Each root contributes its top-level TCR files, with includes expanded
    /// inline. Unreadable, oversized and unsafe files are skipped.
    #[must_use]
    pub fn from_catalogues(installation: Option<&Path>, user: Option<&Path>) -> Self {
        let mut files = Vec::new();
        let mut roots = BTreeSet::new();
        let mut catalogues = Vec::new();
        for (root, imported) in [(installation, false), (user, true)] {
            let Some(root) = root.and_then(trusted_root) else {
                continue;
            };
            if !roots.insert(root.clone()) {
                continue;
            }
            let mut catalogue = Catalogue::new(root, imported);
            // The original uses filesystem enumeration order. Sort within a
            // root so that a restart on a different filesystem is predictable.
            // Each COMPREGY exchanges places with the current first file.
            for path in catalogue.top_level() {
                let primary = path
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case(REGISTRY_FILE));
                files.push((catalogues.len(), path));
                if primary {
                    let last = files.len() - 1;
                    files.swap(0, last);
                }
            }
            catalogues.push(catalogue);
        }
        let mut bar = Bar::default();
        for (index, path) in files {
            // Includes can add buttons to the current group. A stray button
            // in a separate top-level registry cannot modify a previous file.
            let first_group = bar.groups.len();
            catalogues[index].read(&path, &mut bar, first_group, 0);
        }
        Self {
            groups: bar.groups,
            keys: bar.keys.index,
        }
    }
}

#[derive(Default)]
struct Bar {
    groups: Vec<Group>,
    keys: keys::Builder,
}

fn trusted_root(root: &Path) -> Option<PathBuf> {
    let metadata = regular_metadata(root)?;
    if !metadata.is_dir() {
        return None;
    }
    root.canonicalize().ok()
}

fn regular_metadata(path: &Path) -> Option<fs::Metadata> {
    let metadata = path.symlink_metadata().ok()?;
    if metadata.is_symlink() {
        return None;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return None;
        }
    }
    Some(metadata)
}

fn registry(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("tcr"))
}

struct Catalogue {
    root: PathBuf,
    imported: bool,
    directories: BTreeMap<PathBuf, BTreeMap<String, PathBuf>>,
    directory_entries_left: usize,
    seen: BTreeSet<PathBuf>,
    bytes_left: u64,
    lines_left: usize,
}

impl Catalogue {
    const fn new(root: PathBuf, imported: bool) -> Self {
        Self {
            root,
            imported,
            directories: BTreeMap::new(),
            directory_entries_left: MAX_DIRECTORY_ENTRIES,
            seen: BTreeSet::new(),
            bytes_left: MAX_TOTAL_BYTES,
            lines_left: MAX_LINES,
        }
    }

    // Only descend into actual directory entries. No path supplied by a
    // registry is passed directly to the filesystem, even on Windows.
    fn directory(&mut self, folder: &Path) -> &BTreeMap<String, PathBuf> {
        self.directories
            .entry(folder.to_owned())
            .or_insert_with(|| {
                let mut names = BTreeMap::new();
                if let Ok(entries) = folder.read_dir() {
                    for entry in entries.take(self.directory_entries_left) {
                        self.directory_entries_left -= 1;
                        let Ok(entry) = entry else { continue };
                        let path = entry.path();
                        let Some(name) = path.file_name().and_then(|part| part.to_str()) else {
                            continue;
                        };
                        // Match native case-insensitive lookup even on Unix.
                        let current = names
                            .entry(name.to_lowercase())
                            .or_insert_with(|| path.clone());
                        if path < *current {
                            *current = path;
                        }
                    }
                }
                names
            })
    }

    fn top_level(&mut self) -> Vec<PathBuf> {
        let root = self.root.clone();
        self.directory(&root)
            .values()
            .filter(|file| registry(file) && regular_metadata(file).is_some_and(|m| m.is_file()))
            .cloned()
            .collect()
    }

    fn include(&mut self, name: &str) -> Option<PathBuf> {
        if !registry(Path::new(name)) || name.contains(':') || name.len() > 1024 {
            return None;
        }
        let mut path = self.root.clone();
        let mut parts = name.split(['/', '\\']).enumerate().peekable();
        while let Some((depth, part)) = parts.next() {
            if depth >= MAX_DEPTH || part.is_empty() || part == ".." {
                return None;
            }
            if part == "." {
                continue;
            }
            path = self.directory(&path).get(&part.to_lowercase())?.clone();
            if parts.peek().is_some() && !regular_metadata(&path)?.is_dir() {
                return None;
            }
        }
        Some(path)
    }

    fn contents(&mut self, path: &Path) -> Option<Vec<u8>> {
        if self.seen.len() >= MAX_FILES || !self.seen.insert(path.to_owned()) {
            return None;
        }
        let limit = self.bytes_left.min(MAX_FILE_BYTES);
        let meta = regular_metadata(path)?;
        if !meta.is_file()
            || meta.len() > limit
            || !path.canonicalize().ok()?.starts_with(&self.root)
        {
            return None;
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .ok()?
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        let size = u64::try_from(bytes.len()).ok()?;
        if size > limit {
            return None;
        }
        self.bytes_left -= size;
        (!bytes.contains(&0)).then_some(bytes)
    }

    fn read(&mut self, path: &Path, bar: &mut Bar, first_group: usize, depth: usize) {
        if depth >= MAX_DEPTH || self.lines_left == 0 {
            return;
        }
        let Some(bytes) = self.contents(path) else {
            return;
        };
        let Ok(relative) = path.strip_prefix(&self.root) else {
            return;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        let origin = keys::Origin {
            relative: &relative,
            imported: self.imported,
        };
        for raw in bytes.split(|byte| *byte == b'\n') {
            if self.lines_left == 0 {
                break;
            }
            self.lines_left -= 1;
            if raw.len() > MAX_LINE_BYTES {
                continue;
            }
            // The registry wire format is Latin-1. Decode one bounded line at a time.
            let line: String = raw.iter().copied().map(char::from).collect();
            match tcr::Row::installed(&line) {
                tcr::Row::Include(name) => {
                    if let Some(child) = self.include(&name) {
                        self.read(&child, bar, first_group, depth + 1);
                    }
                }
                tcr::Row::Header(header) => {
                    let group = map_group(&header);
                    bar.keys.group(&group, &origin);
                    bar.groups.push(group);
                }
                tcr::Row::Button(button) => {
                    if let Some(group) = bar.groups[first_group..].last_mut() {
                        let entry = map_button(&button);
                        bar.keys.entry(&entry, &origin);
                        group.entries.push(entry);
                    }
                }
                tcr::Row::Other(_) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
