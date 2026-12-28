//! An imported hierarchy opens in a new draft only after the complete
//! electrical projection passes the same checks as a saved project.
use super::{EditorState, parts, with_workspace};
use crate::Snapshot;
use std::path::{Path, PathBuf};
use tiara_circuit::schematic_document::Document;
use tiara_core::macro_file::{Macro, Tsm};
use tiara_format_ports::Export;

mod project;
mod reader;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

async fn choose<R: tauri::Runtime>(window: &tauri::Window<R>) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<tests::Picker>() {
            return picker.choose();
        }
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .set_title("Select the root KiCad schematic")
        .add_filter("KiCad schematic", &["kicad_sch"])
        .pick_file()
        .await
        .map(|file| file.path().to_owned())
}

fn draft(path: &Path) -> Result<(Document, Vec<String>), String> {
    let instances = reader::read(path)?;
    let count = instances.len();
    let mut notes = vec![if count > 1 {
        format!("KiCad import placed {count} sheet instances side by side in one editable draft.")
    } else {
        "KiCad import opened one sheet as an editable draft.".to_owned()
    }];
    let circuit = project::assemble(instances, &mut notes)?;
    let candidate = Macro {
        circuit,
        ..Default::default()
    };
    Tsm.export(&candidate, &mut std::io::sink())
        .map_err(|why| why.to_string())?;
    Ok((candidate.circuit, notes))
}

#[tauri::command]
pub async fn import_kicad_schematic<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    owner: String,
) -> Result<Option<Snapshot>, String> {
    with_workspace(&state, |ws| ws.check_import_owner(&owner))?;
    let Some(path) = choose(&window).await else {
        return Ok(None);
    };
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let (document, mut notes) = tauri::async_runtime::spawn_blocking(move || {
        draft(&path).map_err(|why| format!("{}: {why}", path.display()))
    })
    .await
    .map_err(|why| format!("KiCad import failed: {why}"))??;
    with_workspace(&state, |ws| {
        let mut snapshot = ws.adopt_import(&owner, stem, document)?;
        notes.append(&mut snapshot.notices);
        snapshot.notices = notes;
        Ok(Some(snapshot))
    })
}
