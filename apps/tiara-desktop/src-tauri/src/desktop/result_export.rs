//! Results > File > Export. Only a native picker may choose the destination.
use super::{EditorState, picture_export, with_editor, with_workspace};
use crate::{Editor, Workspace, result_image::ResultImage};
use std::path::PathBuf;

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
enum Target {
    Picture,
    Curve,
    Diagram,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Export {
    id: String,
    name: String,
    sample_revision: Option<String>,
    plot: u32,
    target: Target,
}

impl Export {
    fn decode(frame: &[u8]) -> Result<(Self, &[u8]), String> {
        let (header, bytes) = frame
            .split_first_chunk()
            .ok_or("Missing result identity.")?;
        let size = usize::try_from(u32::from_le_bytes(*header)).map_err(|why| why.to_string())?;
        let (metadata, data) = bytes
            .split_at_checked(size)
            .ok_or("Incomplete result identity.")?;
        let export: Self = serde_json::from_slice(metadata).map_err(|why| why.to_string())?;
        match export.target {
            Target::Picture => {
                ResultImage::decode_picture(data)?;
            }
            Target::Curve | Target::Diagram => {
                if data.is_empty() || data.contains(&0) || std::str::from_utf8(data).is_err() {
                    return Err("Missing or invalid result values.".into());
                }
            }
        }
        Ok((export, data))
    }

    fn validate(&self, editor: &Editor) -> Result<(), String> {
        editor.validate_result_page(&self.id, &self.name, self.sample_revision.as_deref())
    }

    fn dialog(&self) -> rfd::AsyncFileDialog {
        let dialog = rfd::AsyncFileDialog::new();
        match self.target {
            Target::Picture => dialog
                .set_title("Save diagram as image")
                .set_file_name("tinadiag.emf")
                .add_filter("Windows Metafile", &["emf"])
                .add_filter("Bitmap", &["bmp"])
                .add_filter("JPEG", &["jpg", "jpeg"])
                .add_filter("GIF", &["gif"])
                .add_filter("PNG", &["png"]),
            Target::Curve | Target::Diagram => {
                let dialog = dialog
                    .set_file_name("tcurve.txt")
                    .add_filter("Text files", &["txt"]);
                if matches!(self.target, Target::Diagram) {
                    dialog.set_title(format!("Save diagram {}", u64::from(self.plot) + 1))
                } else {
                    dialog
                }
            }
        }
    }

    async fn prepare(
        &self,
        destination: Option<PathBuf>,
        data: &[u8],
    ) -> Result<Option<Output>, String> {
        let Some(path) = destination else {
            return Ok(None);
        };
        let bytes = match self.target {
            Target::Picture => {
                let format = picture_export::format_for(&path)?;
                let owned = data.to_vec();
                tauri::async_runtime::spawn_blocking(move || {
                    picture_export::encode(&ResultImage::decode_picture(&owned)?, format)
                })
                .await
                .map_err(|why| format!("Result export failed: {why}"))??
            }
            Target::Curve | Target::Diagram => {
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
                {
                    return Err("Choose a .txt file for analysis values.".into());
                }
                data.to_vec()
            }
        };
        Ok(Some(Output { path, bytes }))
    }

    fn save(&self, workspace: &mut Workspace, output: &Output) -> Result<String, String> {
        self.validate(workspace.active_mut())?;
        workspace.protect_output_path(&output.path)?;
        tiara_formats::atomic_file::write(&output.path, &output.bytes)
            .map_err(|why| format!("The analysis result could not be saved: {why}"))?;
        Ok(output.path.display().to_string())
    }
}

struct Output {
    path: PathBuf,
    bytes: Vec<u8>,
}

#[tauri::command]
pub async fn export_result(
    state: EditorState<'_>,
    request: tauri::ipc::Request<'_>,
) -> Result<Option<String>, String> {
    let tauri::ipc::InvokeBody::Raw(frame) = request.body() else {
        return Err("Expected binary analysis result data.".into());
    };
    let (export, data) = Export::decode(frame)?;
    with_editor(&state, |editor| export.validate(editor))?;
    let path = export
        .dialog()
        .save_file()
        .await
        .map(|file| file.path().to_owned());
    let output = export.prepare(path, data).await?;
    output
        .map(|output| with_workspace(&state, |workspace| export.save(workspace, &output)))
        .transpose()
}

#[cfg(test)]
mod tests;

/// Read from the captured analysis, never from formatted browser text. Validate
/// again after the picker, since an interactive page can change while it is open.
#[tauri::command]
pub async fn export_result_csd(
    state: EditorState<'_>,
    page_id: String,
    name: String,
    sample_revision: Option<String>,
    plot: u32,
    selected: Vec<usize>,
) -> Result<Option<String>, String> {
    let export = Export {
        id: page_id,
        name,
        sample_revision,
        plot,
        target: Target::Diagram,
    };
    let run = with_editor(&state, |editor| {
        export.validate(editor)?;
        editor.capture_csd(&export.id)
    })?;
    let title = export.name.clone();
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        crate::editor::export_csd(&run, &title, plot as usize, &selected)
    })
    .await
    .map_err(|why| format!("Common Simulation Data export failed: {why}"))??;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Export Common Simulation Data")
        .set_file_name("signals.csd")
        .add_filter("Common Simulation Data", &["csd"])
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_owned();
    with_workspace(&state, |workspace| {
        save_csd(&export, workspace, path, bytes)
    })
    .map(Some)
}

fn save_csd(
    export: &Export,
    workspace: &mut Workspace,
    path: PathBuf,
    bytes: Vec<u8>,
) -> Result<String, String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("csd"))
    {
        return Err("Choose a .csd file for Common Simulation Data.".into());
    }
    export.save(workspace, &Output { path, bytes })
}
