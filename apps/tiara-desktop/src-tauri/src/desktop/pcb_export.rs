use super::{EditorState, with_workspace};
use std::path::PathBuf;

async fn destination<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    stem: &str,
    extension: &str,
) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose(extension);
        }
    }
    let title = match extension {
        "zip" => "Export Altium PCB project",
        "cmp" => "Export REDAC components",
        _ => "Export PCB netlist",
    };
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .add_filter(title, &[extension])
        .set_title(title)
        .set_file_name(format!("{stem}.{extension}"))
        .save_file()
        .await
        .map(|file| file.path().to_owned())
}

#[tauri::command]
pub async fn export_pcb<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    owner: String,
) -> Result<Option<Vec<String>>, String> {
    let export = with_workspace(&state, |workspace| workspace.prepare_pcb(&owner))?;
    let (export, output) =
        tauri::async_runtime::spawn_blocking(move || export.encode().map(|bytes| (export, bytes)))
            .await
            .map_err(|why| format!("PCB export failed: {why}"))??;
    let components = if output.components.is_some() {
        let Some(path) = destination(&window, &export.stem, "cmp").await else {
            return Ok(None);
        };
        Some(path)
    } else {
        None
    };
    let Some(path) = destination(&window, &export.stem, output.extension).await else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| {
        export.write(workspace, &output, &path, components.as_deref())
    })?;
    Ok(Some(
        components
            .iter()
            .chain([&path])
            .map(|p| p.display().to_string())
            .collect(),
    ))
}

#[cfg(all(test, feature = "ipc-tests"))]
pub(super) mod tests;
