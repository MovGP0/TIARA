//! Attached files are scoped to one selected part. Library text never supplies
//! a destination path, and inspecting a part does not decompress its files.
use super::{Store, files, persistence::FIRST_ID};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use tiara_format_kicad_embedded::{Resource, reference, resources};

#[derive(serde::Serialize)]
pub(super) struct Description {
    name: String,
    kind: String,
    checksum: String,
}

impl From<&Resource> for Description {
    fn from(file: &Resource) -> Self {
        Self {
            name: file.name.clone(),
            kind: file.kind.clone(),
            checksum: file.checksum.clone(),
        }
    }
}

pub(super) fn find(files: &[Resource], uri: &str, kind: &str) -> Result<usize, String> {
    let name = reference(uri).map_err(|why| why.to_string())?;
    let index = files
        .iter()
        .position(|file| file.name == name)
        .ok_or_else(|| format!("Missing embedded {kind}: {name}"))?;
    if files[index].kind != kind {
        return Err(format!("Embedded file {name} is not a {kind}."));
    }
    Ok(index)
}

pub(super) fn symbol_files(
    mut definition: String,
    mut parent: impl FnMut(&str) -> Result<String, String>,
) -> Result<Vec<Resource>, String> {
    let mut budget = 32_usize * 1024 * 1024;
    let mut seen = BTreeSet::new();
    let mut files = Vec::new();
    loop {
        if !definition.contains("embedded_files") && !definition.contains("extends") {
            break;
        }
        budget = budget
            .checked_sub(definition.len())
            .ok_or("Embedded symbol references exceed 32 MiB.")?;
        let root = tiara_kicad_sexpr::parse(definition.as_bytes(), "symbol")
            .map_err(|why| why.to_string())?;
        for file in resources(&root).map_err(|why| why.to_string())? {
            // A derived symbol's own attachment shadows the inherited name.
            if !files
                .iter()
                .any(|existing: &Resource| existing.name == file.name)
            {
                if files.len() == 256 {
                    return Err("Too many inherited attachments.".into());
                }
                files.push(file);
            }
        }
        let Some(name) = root.value("extends") else {
            break;
        };
        if seen.len() >= 64 || !seen.insert(name.to_owned()) {
            return Err("Cyclic or excessive embedded symbol inheritance.".into());
        }
        definition = parent(name)?;
    }
    Ok(files)
}

fn selected(store: &Store, id: usize, index: usize) -> Result<Arc<[Resource]>, String> {
    let files = if id < FIRST_ID {
        Arc::clone(&store.get()?.item(id)?.resources)
    } else {
        store.symbols()?.with_resources(id)?.resources
    };
    if index >= files.len() {
        return Err("This embedded file is unavailable. Select the part again.".into());
    }
    Ok(files)
}

#[derive(serde::Serialize)]
pub struct Verification {
    bytes: usize,
    legacy: bool,
}

#[tauri::command]
pub async fn verify_part_resource(
    store: tauri::State<'_, Store>,
    id: usize,
    index: usize,
) -> Result<Verification, String> {
    store
        .blocking(move |catalogue| {
            selected(catalogue, id, index)?[index]
                .verify()
                .map(|(data, legacy)| Verification {
                    bytes: data.len(),
                    legacy,
                })
                .map_err(|why| why.to_string())
        })
        .await
}

fn extension(file: &Resource) -> Result<String, String> {
    let ext = Path::new(&file.name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match (file.kind.as_str(), ext.as_str()) {
        ("font", "ttf" | "otf")
        | ("datasheet", "pdf")
        | ("model", "wrl" | "vrml" | "step" | "stp" | "x3d" | "stl" | "skp") => Ok(ext),
        _ => Err("Saving this embedded file type is unsupported.".into()),
    }
}

fn save(file: &Resource, path: &Path) -> Result<(), String> {
    let path = files::export_destination(path, &extension(file)?)?;
    let bytes = file.decode().map_err(|why| why.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Select a folder.")?)
        .map_err(|why| why.to_string())?;
    temp.write_all(&bytes).map_err(|why| why.to_string())?;
    temp.persist_noclobber(path)
        .map_err(|why| why.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn save_part_resource(
    store: tauri::State<'_, Store>,
    id: usize,
    index: usize,
) -> Result<bool, String> {
    let files = store
        .blocking(move |catalogue| selected(catalogue, id, index))
        .await?;
    let file = &files[index];
    let ext = extension(file)?;
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_title("Save a new copy of an embedded file")
        .set_file_name(files::export_name(&file.name, &ext))
        .add_filter("Embedded file", &[ext.as_str()])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    store
        .blocking(move |_| save(&files[index], destination.path()))
        .await?;
    Ok(true)
}

#[cfg(test)]
mod tests;
