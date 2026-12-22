//! File selection and read-only fabrication preview. No circuit is replaced.

use std::{fs::File, io::Read, path::Path};
use tiara_artwork::Artwork;
use tiara_format_gerber::{FORMAT, Gerber, MAX_BYTES};
use tiara_format_ports::Import;

#[derive(serde::Serialize)]
pub struct Layer {
    name: String,
    geometry: Artwork,
}

fn read_layer(path: &Path) -> Result<Layer, String> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|why| format!("{name}: {why}"))?;
    let geometry = Gerber
        .import(&bytes)
        .map_err(|why| format!("{name}: {why}"))?;
    Ok(Layer { name, geometry })
}

#[tauri::command]
pub async fn open_gerber_layers() -> Result<Option<Vec<Layer>>, String> {
    let Some(files) = rfd::AsyncFileDialog::new()
        .add_filter(FORMAT.name, FORMAT.extensions)
        .pick_files()
        .await
    else {
        return Ok(None);
    };
    if files.len() > 16 {
        return Err("Open at most 16 Gerber layers together.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        files
            .iter()
            .map(|file| read_layer(file.path()))
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    })
    .await
    .map_err(|why| format!("Cannot load Gerber artwork. {why}"))?
}
