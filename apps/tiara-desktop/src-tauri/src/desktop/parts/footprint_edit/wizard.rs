//! The preview and editable library entry are decoded from the same `KiCad`
//! representation. No user-supplied path or raw `KiCad` text crosses IPC.
use std::io::Write;
use std::path::Path;

use serde::Serialize;
use tiara_format_kicad_footprint::{
    FootprintMapper,
    codec::FootprintRecord,
    generate::{self, Spec},
    geometry::geometry,
};
use tiara_format_ports::ImportMapper;
use tiara_kicad_sexpr::parse;

use super::{Preview, Result, Store, error, files, package};

#[cfg(test)]
mod tests;

#[derive(Serialize)]
pub struct Created {
    id: usize,
    path: String,
}

fn preview(spec: &Spec) -> Result<Preview> {
    let source = generate::footprint(spec).map_err(error)?;
    let root = parse(source.as_bytes(), "footprint").map_err(error)?;
    let record = FootprintRecord::read(&root).map_err(error)?;
    Ok(Preview {
        footprint: FootprintMapper.to_model(&record).map_err(error)?,
        geometry: geometry(&root).map_err(error)?,
    })
}

fn create(store: &Store, destination: &Path, spec: &Spec) -> Result<Created> {
    let path = files::export_destination(destination, "kicad_mod")?;
    let folder = path.parent().ok_or("Select a footprint library folder.")?;
    let alias = files::name(folder)?;
    let bytes = generate::footprint(spec).map_err(error)?.into_bytes();
    let mut output = tempfile::NamedTempFile::new_in(folder).map_err(error)?;
    output.write_all(&bytes).map_err(error)?;
    output.as_file().sync_all().map_err(error)?;
    let item = package(&path, &alias, bytes)?;
    let id = store.get()?.add_after(vec![item], || {
        output.persist_noclobber(&path).map_err(|why| {
            format!(
                "Cannot create {}. Choose a new filename. {why}",
                path.display()
            )
        })?;
        Ok(())
    })?;
    Ok(Created {
        id,
        path: path.display().to_string(),
    })
}

#[tauri::command]
pub async fn preview_ic_footprint(store: tauri::State<'_, Store>, spec: Spec) -> Result<Preview> {
    store.blocking(move |_| preview(&spec)).await
}

#[tauri::command]
pub async fn create_ic_footprint(
    store: tauri::State<'_, Store>,
    spec: Spec,
) -> Result<Option<Created>> {
    // Sanitize the suggested name independently of the frontend's preview.
    let filename = spec.filename().map_err(error)?;
    let Some(destination) = rfd::AsyncFileDialog::new()
        .set_title("Create a new KiCad footprint")
        .add_filter("KiCad footprint", &["kicad_mod"])
        .set_file_name(filename)
        .save_file()
        .await
    else {
        return Ok(None);
    };
    store
        .blocking(move |store| create(store, destination.path(), &spec).map(Some))
        .await
}
