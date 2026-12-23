//! Insert > Graphics (`mnGraphicsClick`, `FUN_01c83fb0`).
use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::{
    EditorPreferenceState, EditorState, schematic_editor_options, with_editor, with_snapshot,
};
use tiara_circuit::schematic_file::EmbeddedPicture;
use tiara_format_ports::{Format, Import};

const JPEG: Format = Format {
    extensions: &["jpg", "jpeg", "jpe", "jfif"],
    ..tiara_format_jpeg::FORMAT
};
const FORMATS: [Format; 6] = [
    tiara_format_emf::FORMAT,
    tiara_format_wmf::FORMAT,
    tiara_format_bmp::FORMAT,
    JPEG,
    tiara_format_gif::FORMAT,
    tiara_format_png::FORMAT,
];

fn read(path: &Path, gif: bool) -> Result<EmbeddedPicture, String> {
    const LIMIT: u64 = 64 << 20;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    let format = FORMATS
        .iter()
        .find(|f| {
            f.extensions
                .iter()
                .any(|e| e.eq_ignore_ascii_case(extension))
        })
        .ok_or("Choose a PNG, JPEG, GIF, BMP, EMF or WMF picture.")?;
    let file = File::open(path).map_err(|why| format!("Cannot open {}: {why}", path.display()))?;
    let info = file.metadata().map_err(|why| why.to_string())?;
    if !info.is_file() || info.len() > LIMIT {
        return Err("Choose a picture file of at most 64 MiB.".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| format!("Cannot read {}: {why}", path.display()))?;
    if bytes.len() > 64 << 20 {
        return Err("The picture exceeds 64 MiB.".into());
    }
    decode(&bytes, *format, gif).map_err(|why| format!("Cannot insert {}: {why}", path.display()))
}

fn decode(bytes: &[u8], format: Format, gif: bool) -> Result<EmbeddedPicture, String> {
    let picture = match format {
        tiara_format_emf::FORMAT => tiara_format_emf::Emf.import(bytes),
        tiara_format_wmf::FORMAT => tiara_format_wmf::Wmf.import(bytes),
        _ => {
            let pixels = match format {
                tiara_format_bmp::FORMAT => tiara_format_bmp::Bmp.import(bytes),
                JPEG => tiara_format_jpeg::Jpeg.import(bytes),
                tiara_format_gif::FORMAT => tiara_format_gif::Gif.import(bytes),
                tiara_format_png::FORMAT => tiara_format_png::Png.import(bytes),
                _ => return Err("Unsupported picture format.".into()),
            }
            .map_err(|why| why.to_string())?;
            if gif && format == tiara_format_gif::FORMAT {
                // Keep the original palette and transparent index after validation.
                return EmbeddedPicture::from_gif(bytes).map_err(|why| why.to_string());
            }
            return crate::result_image::embed_bitmap(&pixels, gif);
        }
    }
    .map_err(|why| why.to_string())?;
    // Check native frame geometry and playback before publishing a placement.
    crate::editor::schematic_picture_preview(&picture)?;
    Ok(picture)
}

#[tauri::command]
pub async fn insert_graphics(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    owner: String,
) -> Result<Option<crate::Snapshot>, String> {
    let source = with_editor(&state, |editor| editor.prepare_graphics(&owner))?;
    let gif = schematic_editor_options(preferences)?.save_picture_as_gif;
    let extensions: Vec<_> = FORMATS
        .iter()
        .flat_map(|f| f.extensions.iter().copied())
        .collect();
    let dialog = rfd::AsyncFileDialog::new()
        .set_title("Insert graphics")
        .add_filter("Pictures", &extensions);
    let dialog = FORMATS
        .iter()
        .fold(dialog, |picker, f| picker.add_filter(f.name, f.extensions));
    let Some(file) = dialog.pick_file().await else {
        return Ok(None);
    };
    let picture = tauri::async_runtime::spawn_blocking(move || read(file.path(), gif))
        .await
        .map_err(|why| format!("The picture reader failed: {why}"))??;
    with_snapshot(&state, |editor| source.stage(editor, picture)).map(Some)
}

#[cfg(test)]
mod tests;
