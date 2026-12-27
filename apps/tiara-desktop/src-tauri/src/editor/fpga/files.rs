//! Stage both files and roll back the first by identity if the second name is taken.
use super::{Reply, Workspace};
use same_file::Handle;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use tiara_core::{fpga_constraints::ConstraintTarget, fpga_project::Project};

pub(super) fn check_stem(entity: &str) -> Result<(), String> {
    // The generator has already checked VHDL identifiers. Also exclude Windows
    // device names on every platform so exported projects stay portable.
    let upper = entity.to_ascii_uppercase();
    if !entity.starts_with(|c: char| c.is_ascii_alphabetic())
        || !entity
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || matches!(upper.as_str(), "CON" | "NUL" | "AUX" | "PRN")
        || matches!(
            upper.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
    {
        return Err("Choose a portable entity name for the FPGA files.".into());
    }
    Ok(())
}

pub(super) struct Pair {
    vhdl: PathBuf,
    constraints: PathBuf,
    source: NamedTempFile,
    pins: NamedTempFile,
}

pub(super) fn stage(folder: &Path, text: &str) -> Result<NamedTempFile, String> {
    let write = || -> std::io::Result<NamedTempFile> {
        let mut file = NamedTempFile::new_in(folder)?;
        file.write_all(text.as_bytes())?;
        file.as_file().sync_all()?;
        Ok(file)
    };
    write().map_err(|why| format!("Cannot stage FPGA files in {}. {why}", folder.display()))
}

pub(super) fn install(temp: NamedTempFile, path: &Path) -> Result<fs::File, String> {
    temp.persist_noclobber(path).map_err(|why| {
        format!(
            "Cannot create {}. Choose a new file name. {}",
            path.display(),
            why.error
        )
    })
}

impl Pair {
    pub(super) fn stage(
        folder: &Path,
        entity: &str,
        format: ConstraintTarget,
        project: &Project,
    ) -> Result<Self, String> {
        if !folder.is_absolute() || folder.to_str().is_none() {
            return Err("Select a folder with an absolute Unicode path.".into());
        }
        let vhdl = folder.join(format!("{entity}.vhd"));
        let constraints = folder.join(format!("{entity}{}", format.extension()));
        for path in [&vhdl, &constraints] {
            if path.try_exists().map_err(|why| why.to_string())? {
                return Err(format!(
                    "{} already exists. Choose a new entity or folder.",
                    path.display()
                ));
            }
        }
        Ok(Self {
            vhdl,
            constraints,
            source: stage(folder, &project.vhdl)?,
            pins: stage(folder, &project.constraints)?,
        })
    }

    pub(super) fn publish(self, workspace: &Workspace) -> Result<Reply, String> {
        let Self {
            vhdl,
            constraints,
            source,
            pins,
        } = self;
        workspace.protect_output_path(&vhdl)?;
        workspace.protect_output_path(&constraints)?;
        let first = install(source, &vhdl)?;
        if let Err(why) = install(pins, &constraints) {
            let removed = Handle::from_file(first).and_then(|ours| {
                if Handle::from_path(&vhdl)? != ours {
                    return Err(std::io::Error::other("File identity changed."));
                }
                fs::remove_file(&vhdl)
            });
            return match removed {
                Ok(()) => Err(why),
                Err(error) => Err(format!(
                    "{why} Could not roll back {}. {error}",
                    vhdl.display()
                )),
            };
        }
        Ok(Reply::Saved { vhdl, constraints })
    }
}
