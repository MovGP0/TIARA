//! Standalone equation artwork. Render before prompting, with no change to the TEQ checkpoint.
use super::{EditorState, ExitPending, Ordering, picture_export, with_workspace};
use crate::{Workspace, result_image::ResultImage};
use std::path::Path;

pub(super) mod mathcad;
mod svg;
#[cfg(test)]
mod tests;

struct Artwork {
    filter: &'static str,
    extension: &'static str,
    bytes: Vec<u8>,
}

impl Artwork {
    fn prepare(request: &[u8]) -> Result<Self, String> {
        let (tag, body) = request
            .split_first_chunk::<3>()
            .ok_or("Missing equation export format.")?;
        let (filter, extension, format) = match tag {
            b"svg" => {
                return Ok(Self {
                    filter: "SVG file",
                    extension: "svg",
                    bytes: svg::encode(body)?,
                });
            }
            b"bmp" => ("Bitmap file", "bmp", tiara_format_bmp::FORMAT),
            b"jpg" => ("JPEG file", "jpg", tiara_format_jpeg::FORMAT),
            b"emf" => ("Windows Metafile", "emf", tiara_format_emf::FORMAT),
            _ => return Err("Unknown equation export format.".into()),
        };
        let image = ResultImage::decode_picture(body)?;
        let bytes = picture_export::encode(&image, format)?;
        Ok(Self {
            filter,
            extension,
            bytes,
        })
    }

    fn write(&self, workspace: &Workspace, path: &Path) -> Result<(), String> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if !(ext.eq_ignore_ascii_case(self.extension)
            || self.extension == "jpg" && ext.eq_ignore_ascii_case("jpeg"))
        {
            return Err(format!(
                "Choose a .{} file for this equation export.",
                self.extension
            ));
        }
        workspace.protect_output_path(path)?;
        tiara_formats::atomic_file::write(path, &self.bytes)
            .map_err(|why| format!("{}: {why}", path.display()))
    }
}

#[tauri::command]
pub async fn export_equation_drawing(
    state: EditorState<'_>,
    exiting: tauri::State<'_, ExitPending>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    let tauri::ipc::InvokeBody::Raw(data) = request.body() else {
        return Err("Expected binary equation artwork.".into());
    };
    let frame = data.clone();
    let artwork = tauri::async_runtime::spawn_blocking(move || Artwork::prepare(&frame))
        .await
        .map_err(|why| format!("Equation rendering failed: {why}"))??;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export equation")
        .add_filter(artwork.filter, &[artwork.extension])
        .set_file_name(format!("tinaequ.{}", artwork.extension))
        .save_file()
        .await
    else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        artwork.write(workspace, file.path())
    })?;
    Ok(Some(file.path().display().to_string()))
}
