use super::{Arc, BTreeSet, FplSource, Index, Path, Record, fpl_footprint};
use crate::desktop::library_files::read;
use std::{fs, io, path::PathBuf};
use tiara_format_fpl::{Fpl, Mapper};
use tiara_format_ports::{Import, ImportMapper};

#[derive(Default)]
pub(super) struct Scan {
    loaded: BTreeSet<PathBuf>,
    issues: Vec<(&'static str, Option<String>, String)>,
    bytes: usize,
    records: usize,
}

impl Scan {
    pub(super) fn loaded(&self, root: &Path, name: &str) -> bool {
        !self.loaded.is_empty()
            && root
                .join(name)
                .canonicalize()
                .is_ok_and(|path| self.loaded.contains(&path))
    }

    pub(super) fn problem(&self, library: &str, first: Option<&Record>) -> Option<String> {
        self.issues
            .iter()
            .find(|(tier, file, _)| {
                !(first.is_some_and(|item| item.source.origin == "installation")
                    && *tier == "catalog")
                    && (library.is_empty()
                        || file
                            .as_ref()
                            .is_none_or(|f| f.eq_ignore_ascii_case(library)))
            })
            .map(|(_, _, issue)| issue.clone())
    }

    pub(super) fn directory(&mut self, origin: &'static str, root: &Path, index: &mut Index) {
        let paths = match libraries(root) {
            Ok(paths) => paths,
            Err(error) => {
                self.issues.push((
                    origin,
                    None,
                    format!("Cannot check {origin} FPL libraries: {error}"),
                ));
                return;
            }
        };
        for (name, path) in paths {
            if let Err(why) = self.file(origin, &path, &name, index) {
                let message = format!("Cannot check {origin} {name}: {why}");
                self.issues.push((origin, Some(name), message));
            }
        }
    }

    fn file(
        &mut self,
        origin: &str,
        path: &Path,
        name: &str,
        index: &mut Index,
    ) -> Result<(), String> {
        let key = path.canonicalize().map_err(|why| why.to_string())?;
        if self.loaded.contains(&key) {
            return Ok(());
        }
        let remaining = (128 * 1024 * 1024usize).saturating_sub(self.bytes);
        let bytes = read(path, remaining.min(16 * 1024 * 1024))?;
        self.bytes += bytes.len();
        let library = Fpl.import(&bytes).map_err(|e| e.to_string())?;
        let records = library.footprints().map_err(|e| e.to_string())?;
        self.records += records.len();
        if self.records > 50_000 {
            return Err("FPL scan limit of 50,000 records exceeded.".into());
        }
        for record in records {
            if let Some(matches) = index.get_mut(&record.entry.name.to_ascii_lowercase()) {
                let model = Mapper
                    .to_model(&record)
                    .map_err(|error| error.to_string())
                    .and_then(fpl_footprint)
                    .map(Arc::new);
                matches.push(Record {
                    source: FplSource {
                        library: name.into(),
                        record: record.index,
                        origin: origin.into(),
                    },
                    model,
                });
            }
        }
        self.loaded.insert(key);
        Ok(())
    }
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

fn libraries(root: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    match fs::symlink_metadata(root) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(why) => return Err(why),
        Ok(meta) if linked(&meta) => return Ok(Vec::new()),
        _ => {}
    }
    let mut paths = Vec::new();
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("fpl"))
        {
            continue;
        }
        let meta = fs::symlink_metadata(&path)?;
        if !meta.is_file() || linked(&meta) {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| io::Error::other("Invalid FPL filename."))?;
        if paths.len() >= 512 {
            return Err(io::Error::other(
                "FPL directory limit of 512 files exceeded.",
            ));
        }
        paths.push((name.to_owned(), path));
    }
    paths.sort_unstable();
    Ok(paths)
}
