//! Prepare private source caches first. The single published index and the
//! inventory change together under the library and workspace locks.

use std::cmp::Ordering;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use tiara_circuit::device_catalogue;
use tiara_circuit::spice_macro_index::{INDEX_FILE, Index, RefreshMode, refresh};
use tiara_formats::{application_paths::MIGRATED_SPICE_FOLDER, atomic_file};

use super::ComponentLibrary;
use crate::{LibraryReload, Workspace};

#[cfg(test)]
#[path = "spice_index_tests.rs"]
mod tests;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Recompile,
    Rebuild,
}

pub struct Pending {
    replacement: ComponentLibrary,
    index: Option<Publication>,
}

struct Publication {
    path: PathBuf,
    bytes: Vec<u8>,
    message: String,
}

impl ComponentLibrary {
    pub(crate) fn prepare_reload(&self, mode: Option<Mode>) -> io::Result<Pending> {
        let folder = self.user_catalogue.as_deref().ok_or_else(|| {
            io::Error::other("The writable TIARA catalogue folder is unavailable.")
        })?;
        let root = self.root.as_deref();
        // A migration already copied the selected files. Its inventory-only
        // reload must not require a SPICE compiler or a valid index.
        let index = mode.map(|mode| prepare(root, folder, mode)).transpose()?;
        Ok(Pending {
            replacement: Self::with_user_catalogue(root, folder),
            index,
        })
    }
}

impl Pending {
    pub(crate) fn publish(
        self,
        workspace: &mut Workspace,
        library: &mut ComponentLibrary,
    ) -> io::Result<LibraryReload> {
        if let Some(index) = &self.index {
            atomic_file::write(&index.path, &index.bytes)?;
        }
        let mut result = workspace.replace_library(library, self.replacement);
        if let Some(index) = self.index {
            result.message = format!("{} {}", index.message, result.message);
        }
        Ok(result)
    }
}

fn prepare(root: Option<&Path>, folder: &Path, mode: Mode) -> io::Result<Publication> {
    let migrated = folder.join(MIGRATED_SPICE_FOLDER);
    let installed = root.map(device_catalogue::folder_in);
    let mut sources = Vec::new();
    for path in installed.iter().chain([&migrated]) {
        if path.try_exists()? {
            let source = fs::canonicalize(path)?;
            if !sources.contains(&source) {
                sources.push(source);
            }
        }
    }
    if sources.is_empty() {
        return Err(io::Error::other(
            "No installed or migrated SPICE library folder was found.",
        ));
    }
    let mut protected = sources.clone();
    if let Some(root) = root.filter(|path| path.exists()) {
        protected.push(fs::canonicalize(root)?);
    }
    let output = folder.join("SpiceIndexes");
    ensure_outside(&output, &protected)?;
    fs::create_dir_all(&output)?;
    let mut compiled = 0;
    let mut reused = 0;
    let mut unpaired = 0;
    let mut tables = std::array::from_fn(|_| Vec::new());
    for source in sources {
        let native = if matches!(mode, Mode::Recompile)
            && installed
                .as_ref()
                .is_some_and(|path| same_file::is_same_file(path, &source).unwrap_or(false))
        {
            installed_index(&source)?
        } else {
            None
        };
        let index = if let Some(index) = native {
            reused += 1;
            index
        } else {
            let cache = source_cache(&output, &source, &protected)?;
            let operation = match mode {
                Mode::Recompile => RefreshMode::Recompile,
                Mode::Rebuild => RefreshMode::Rebuild,
            };
            let report = refresh(&source, &cache, operation, compare_names)?;
            compiled += report.compiled;
            reused += report.reused;
            unpaired += report.unpaired.len();
            Index::read(&report.index)?
        };
        for (combined, rows) in tables.iter_mut().zip(index.tables()) {
            combined.extend_from_slice(rows);
        }
    }
    for table in &mut tables {
        table.sort_by(|a, b| compare_names(&a.name, &b.name));
    }
    Ok(Publication {
        path: output.join(INDEX_FILE),
        bytes: Index::from_tables(tables).encode()?,
        message: format!(
            "SPICE indexes compiled {compiled}, reused {reused}, unpaired files {unpaired}."
        ),
    })
}

// The installed aggregate has no per-library ownership field. Reuse it as
// a unit only while every library is at least as old as the supplied index.
fn installed_index(source: &Path) -> io::Result<Option<Index>> {
    let Some(parent) = source.parent() else {
        return Ok(None);
    };
    let path = parent.join(INDEX_FILE);
    if !path.try_exists()? {
        return Ok(None);
    }
    let indexed = path.metadata()?.modified()?;
    let mut found = false;
    for entry in fs::read_dir(source)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lib"))
        {
            found = true;
            if path.metadata()?.modified()? > indexed {
                return Ok(None);
            }
        }
    }
    Ok(if found { Index::read(&path).ok() } else { None })
}

fn ensure_outside(path: &Path, protected: &[PathBuf]) -> io::Result<()> {
    for parent in path.ancestors().filter(|p| !p.as_os_str().is_empty()) {
        if parent.try_exists()? {
            let resolved = fs::canonicalize(parent)?;
            if protected.iter().any(|source| resolved.starts_with(source)) {
                return Err(io::Error::other(
                    "SPICE indexes cannot be written inside a source folder or installation.",
                ));
            }
            break;
        }
    }
    Ok(())
}

fn source_cache(output: &Path, source: &Path, protected: &[PathBuf]) -> io::Result<PathBuf> {
    // Hash only for a short directory name. Check the full identity before
    // reusing any same-named .IND, even if a different installation is older.
    let mut hash = DefaultHasher::new();
    source.hash(&mut hash);
    let cache = output.join(format!("source-{:016x}", hash.finish()));
    ensure_outside(&cache, protected)?;
    let owner = cache.join("source.path");
    let identity = source.as_os_str().as_encoded_bytes();
    match fs::create_dir(&cache) {
        Ok(()) => atomic_file::write(&owner, identity)?,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if fs::read(&owner)? != identity {
                return Err(io::Error::other(
                    "The SPICE index cache belongs to another source.",
                ));
            }
        }
        Err(error) => return Err(error),
    }
    Ok(cache)
}

#[cfg(windows)]
fn compare_names(left: &[u8], right: &[u8]) -> Ordering {
    use windows_sys::Win32::Globalization::{
        CSTR_EQUAL, CompareStringEx, LOCALE_NAME_INVARIANT, NORM_IGNORECASE,
    };
    // Native records have one-byte lengths. Pass explicit counts because the
    // names in an index are not NUL-terminated.
    if left.is_empty() || right.is_empty() {
        return left.cmp(right);
    }
    if let (Ok(a), Ok(b)) = (u8::try_from(left.len()), u8::try_from(right.len())) {
        // Use the catalogue reader's byte-to-Unicode mapping, independent of
        // the current Windows ANSI code page.
        let wide = |name: &[u8]| {
            let mut buffer = [0_u16; u8::MAX as usize];
            for (unit, &byte) in buffer.iter_mut().zip(name) {
                *unit = u16::from(byte);
            }
            buffer
        };
        let first = wide(left);
        let second = wide(right);
        // SAFETY: Both slices remain live for the call and counts equal their lengths.
        let result = unsafe {
            CompareStringEx(
                LOCALE_NAME_INVARIANT,
                NORM_IGNORECASE,
                first.as_ptr(),
                i32::from(a),
                second.as_ptr(),
                i32::from(b),
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        };
        if result != 0 {
            return result.cmp(&CSTR_EQUAL);
        }
    }
    left.cmp(right)
}

#[cfg(not(windows))]
fn compare_names(left: &[u8], right: &[u8]) -> Ordering {
    left.iter()
        .map(u8::to_ascii_uppercase)
        .cmp(right.iter().map(u8::to_ascii_uppercase))
}
