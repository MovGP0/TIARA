//! Native picker paths define the only folder from which drafts are linked.
use super::{Format, Picked, Prepared};
use std::path::{Path, PathBuf};
use tiara_core::lesson::{TaskSet, linked_path};

pub(super) fn display(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(network) = path.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{network}");
    }
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

fn directory(path: &Path) -> Result<PathBuf, String> {
    path.parent()
        .ok_or("Choose a file inside a folder.")?
        .canonicalize()
        .map_err(|why| why.to_string())
}

fn relative(folder: &Path, path: &Path) -> Result<String, String> {
    let part = path
        .strip_prefix(folder)
        .map_err(|_| "Keep linked drafts inside the task set folder or one of its subfolders.")?;
    let text = part
        .to_str()
        .ok_or("Choose a UTF-8 file name.")?
        .replace('\\', "/");
    if linked_path(folder, &text)? != path {
        return Err("Cannot represent this circuit with a portable relative path.".into());
    }
    Ok(text)
}

pub(super) fn pick(base: Option<&Path>, chosen: &Path) -> Result<Prepared, String> {
    let path = chosen.canonicalize().map_err(|why| why.to_string())?;
    let folder = base.map_or_else(|| directory(&path), |path| Ok::<_, String>(path.to_owned()))?;
    let file = relative(&folder, &path)?;
    let document = tiara_core::macro_file::read(&path)
        .map_err(|why| why.to_string())?
        .circuit;
    let mut versions = vec![0];
    versions.extend(document.exam().versions());
    Ok(Prepared::Pick(folder, Picked { file, versions }))
}

pub(super) fn load(path: &Path) -> Result<Prepared, String> {
    let folder = directory(path)?;
    let bytes = std::fs::read(path).map_err(|why| why.to_string())?;
    let set = TaskSet::decode(&bytes)?;
    set.load(&folder)?;
    Ok(Prepared::Load(folder, set))
}

fn destination(chosen: &Path, extension: &str) -> Result<PathBuf, String> {
    let mut path = chosen.to_owned();
    if path.extension().is_none() {
        path.set_extension(extension);
        if path.exists() {
            return Err(format!(
                "Select the existing .{extension} file to confirm replacement."
            ));
        }
    }
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
    {
        return Err(format!("Choose a filename ending in .{extension}."));
    }
    Ok(path)
}

pub(super) fn export(format: Format, chosen: &Path) -> Result<Prepared, String> {
    Ok(Prepared::Export {
        format,
        path: destination(chosen, format.extension())?,
    })
}

pub(super) fn save(mut set: TaskSet, base: &Path, chosen: &Path) -> Result<Prepared, String> {
    let path = destination(chosen, "tiara-exam")?;
    let folder = directory(&path)?;
    for task in &mut set.tasks {
        task.file = relative(&folder, &linked_path(base, &task.file)?)?;
    }
    set.load(&folder)?;
    let bytes = set.encode()?;
    Ok(Prepared::Save {
        folder,
        path,
        set,
        bytes,
    })
}
