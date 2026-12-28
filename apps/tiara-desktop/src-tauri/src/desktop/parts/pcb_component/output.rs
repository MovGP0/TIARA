//! User-picked files only. Save a new macro, then register it. Undo both
//! writes on publication failure, leaving concurrent file changes alone.
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::desktop::library_files::read;
use tiara_circuit::component_registry::pcb::register;

const LIMIT: usize = 8 * 1024 * 1024;

pub(super) struct Paths {
    pub(super) file: PathBuf,
    pub(super) registry: PathBuf,
    previous: Option<Vec<u8>>,
}

impl Paths {
    pub(super) fn new(file: PathBuf, registry: PathBuf, append: bool) -> Result<Self, String> {
        for (path, extension) in [(&file, "tsm"), (&registry, "tcr")] {
            if !path.is_absolute()
                || !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
            {
                return Err(format!("Select a .{extension} file."));
            }
        }
        let previous = if append {
            if !registry.symlink_metadata().map_err(error)?.is_file() {
                return Err("Select a regular registry file.".into());
            }
            Some(read(&registry, LIMIT)?)
        } else {
            None
        };
        Ok(Self {
            file,
            registry,
            previous,
        })
    }

    fn set_registry(&self, bytes: &[u8]) -> Result<(), String> {
        if let Some(old) = &self.previous {
            if *old != read(&self.registry, LIMIT)? {
                return Err("Registry changed. Select it again.".into());
            }
            tiara_formats::atomic_file::write(&self.registry, bytes).map_err(error)
        } else {
            create(&self.registry, bytes)
        }
    }

    pub(super) fn publish(
        &self,
        group: &str,
        name: &str,
        bytes: &[u8],
        commit: impl FnOnce() -> Result<usize, String>,
    ) -> Result<usize, String> {
        let registration = register(
            self.previous.as_deref().unwrap_or_default(),
            group,
            name,
            &self.file,
        )?;
        if registration.len() > LIMIT {
            return Err("The component registry would exceed 8 MiB.".into());
        }
        create(&self.file, bytes)?;
        if let Err(why) = self.set_registry(&registration) {
            rollback(&self.file, bytes, None).map_err(|e| format!("{why} {e}"))?;
            return Err(why);
        }
        match commit() {
            Ok(id) => Ok(id),
            Err(why) => {
                rollback(&self.registry, &registration, self.previous.as_deref())
                    .map_err(|e| format!("{why} {e}"))?;
                rollback(&self.file, bytes, None).map_err(|e| format!("{why} {e}"))?;
                Err(why)
            }
        }
    }
}

fn error(e: std::io::Error) -> String {
    e.to_string()
}

fn create(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing output folder.")?)
        .map_err(error)?;
    tmp.write_all(bytes).map_err(error)?;
    tmp.as_file().sync_all().map_err(error)?;
    tmp.persist_noclobber(path).map_err(|e| {
        format!(
            "Cannot create {}. Choose a new filename. {e}",
            path.display()
        )
    })?;
    Ok(())
}

fn rollback(path: &Path, expected: &[u8], previous: Option<&[u8]>) -> Result<(), String> {
    if read(path, expected.len())? != expected {
        return Err(format!(
            "{} changed during saving. Review the saved files.",
            path.display()
        ));
    }
    previous
        .map_or_else(
            || std::fs::remove_file(path),
            |data| tiara_formats::atomic_file::write(path, data),
        )
        .map_err(error)
}
