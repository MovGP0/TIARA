//! Recompile paired libraries and publish their merged macro index.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::device_catalogue;

use super::{Index, Record, TABLE_COUNT, compile_readable_spice, invalid};

pub const INDEX_FILE: &str = "SPMACROS.IND";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefreshMode {
    Recompile,
    Rebuild,
}

#[derive(Debug, PartialEq, Eq)]
pub struct RefreshReport {
    pub index: PathBuf,
    pub compiled: usize,
    pub reused: usize,
    pub unpaired: Vec<PathBuf>,
}

#[derive(Default)]
struct SourceFiles {
    library: Option<PathBuf>,
    descriptor: Option<PathBuf>,
    index: Option<PathBuf>,
}

/// Refreshes an aggregate and its per-library caches in an existing writable
/// directory reserved for this source root. The caller supplies the native name collation.
///
/// Normal recompilation reuses valid current indexes. A forced rebuild
/// recompiles every paired library. A source folder is always read-only.
///
/// # Errors
/// A paired library that needs recompiling must be readable by the SPICE
/// compiler. Invalid inputs and failed writes leave the previous aggregate
/// in place. Cached files that were already published can be reused on retry.
pub fn refresh(
    source: &Path,
    destination: &Path,
    mode: RefreshMode,
    compare_names: impl Fn(&[u8], &[u8]) -> Ordering,
) -> io::Result<RefreshReport> {
    let source = fs::canonicalize(source)?;
    let files = discover(&source)?;
    let destination = fs::canonicalize(destination)?;
    if !destination.is_dir() || destination.starts_with(&source) {
        return Err(invalid(
            "The SPICE macro index destination must be a directory outside its source",
        ));
    }

    let mut report = RefreshReport {
        index: destination.join(INDEX_FILE),
        compiled: 0,
        reused: 0,
        unpaired: Vec::new(),
    };
    let mut aggregate: [Vec<Record>; TABLE_COUNT] = std::array::from_fn(|_| Vec::new());
    let mut pending = Vec::new();
    let mut inputs = Vec::new();
    for files in files.into_values() {
        let (library, descriptor) = match (files.library, files.descriptor) {
            (Some(library), Some(descriptor)) => (library, descriptor),
            (Some(path), None) | (None, Some(path)) => {
                report.unpaired.push(path);
                continue;
            }
            (None, None) => continue,
        };
        let cache = destination
            .join(library.file_name().unwrap_or_default())
            .with_extension("IND");
        if cache
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case(INDEX_FILE))
        {
            return Err(invalid(
                "A library named SPMACROS conflicts with the aggregate index",
            ));
        }
        let modified = modified_at(&library)?;
        let descriptor_modified = modified_at(&descriptor)?;
        let cached = (mode == RefreshMode::Recompile)
            .then(|| reusable_index(&cache, files.index.as_deref(), modified))
            .flatten();
        let mut tables = if let Some((index, owned)) = cached {
            report.reused += 1;
            if !owned {
                pending.push((cache, index.encode()?));
            }
            index.tables
        } else {
            let bytes = fs::read(&library)?;
            let mut rows = compile_readable_spice(&bytes).map_err(|why| {
                io::Error::new(why.kind(), format!("{}: {why}", library.display()))
            })?;
            check_macro_tables(&descriptor, &rows)?;
            sort_tables(&mut rows, &compare_names);
            let index = Index::from_tables(rows);
            pending.push((cache, index.encode()?));
            report.compiled += 1;
            index.tables
        };
        inputs.extend([(library, modified), (descriptor, descriptor_modified)]);
        for (combined, library_rows) in aggregate.iter_mut().zip(&mut tables) {
            combined.append(library_rows);
        }
    }
    sort_tables(&mut aggregate, &compare_names);
    let encoded = Index::from_tables(aggregate).encode()?;
    for (path, modified) in inputs {
        if modified_at(&path)? != modified {
            return Err(io::Error::other(format!(
                "{} changed during indexing",
                path.display()
            )));
        }
    }
    for (path, bytes) in pending {
        tiara_formats::atomic_file::write(&path, &bytes)?;
    }
    tiara_formats::atomic_file::write(&report.index, &encoded)?;
    Ok(report)
}

fn check_macro_tables(path: &Path, rows: &[Vec<Record>; TABLE_COUNT]) -> io::Result<()> {
    let bytes = fs::read(path)?;
    let descriptor = device_catalogue::decode(&bytes);
    for line in descriptor.lines().skip(1) {
        // FUN_01711cd0 dispatches S-parameter and VHDL descriptions separately.
        let Some(kind) = line.split_whitespace().next() else {
            continue;
        };
        let missing = match kind {
            "SPARAMS2P" => rows[2].is_empty(),
            "SPARAMS1P" => rows[3].is_empty(),
            "VHDLMACRO" => rows[4].is_empty(),
            "TSMMACRO" => true,
            _ => false,
        };
        if missing {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "{}: {kind} entries without readable blocks require an external index",
                    path.display()
                ),
            ));
        }
    }
    Ok(())
}

fn discover(folder: &Path) -> io::Result<BTreeMap<OsString, SourceFiles>> {
    let mut files = BTreeMap::<_, SourceFiles>::new();
    for file in fs::read_dir(folder)? {
        let path = file?.path();
        let Some(stem) = path.file_stem() else {
            continue;
        };
        let Some(extension) = path.extension() else {
            continue;
        };
        if !path.is_file()
            || path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(INDEX_FILE))
        {
            continue;
        }
        let group = files.entry(stem.to_ascii_lowercase()).or_default();
        let target = if extension.eq_ignore_ascii_case("LIB") {
            &mut group.library
        } else if extension.eq_ignore_ascii_case("TLD") {
            &mut group.descriptor
        } else if extension.eq_ignore_ascii_case("IND") {
            &mut group.index
        } else {
            continue;
        };
        if let Some(previous) = target.replace(path) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Ambiguous SPICE library file name: {}", previous.display()),
            ));
        }
    }
    Ok(files)
}

fn modified_at(path: &Path) -> io::Result<SystemTime> {
    fs::metadata(path)?.modified()
}

fn reusable_index(
    cache: &Path,
    sidecar: Option<&Path>,
    source_modified: SystemTime,
) -> Option<(Index, bool)> {
    std::iter::once((cache, true))
        .chain(sidecar.map(|path| (path, false)))
        .find_map(|(path, owned)| {
            if modified_at(path).ok()? < source_modified {
                return None;
            }
            let bytes = fs::read(path).ok()?;
            let index = if owned {
                Index::decode(&bytes)
            } else {
                Index::decode_library(&bytes)
            };
            Some((index.ok()?, owned))
        })
}

fn sort_tables(
    tables: &mut [Vec<Record>; TABLE_COUNT],
    compare_names: &impl Fn(&[u8], &[u8]) -> Ordering,
) {
    for table in tables {
        table.sort_by(|left, right| compare_names(&left.name, &right.name));
    }
}
