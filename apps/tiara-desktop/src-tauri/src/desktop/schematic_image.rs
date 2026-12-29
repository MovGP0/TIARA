use super::{EditorState, with_workspace};
use crate::{Snapshot, editor::schematic_image::Candidate};

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

#[tauri::command]
pub async fn import_schematic_image(
    state: EditorState<'_>,
    owner: String,
    name: String,
    circuit: Candidate,
) -> Result<Snapshot, String> {
    with_workspace(&state, |ws| ws.check_import_owner(&owner))?;
    let name = name.trim();
    if name.is_empty()
        || name.len() > 255
        || name.contains(['/', '\\'])
        || name.contains(char::is_control)
    {
        return Err("Enter a short drawing name without a path.".into());
    }
    let document = tauri::async_runtime::spawn_blocking(move || circuit.draft())
        .await
        .map_err(|why| format!("Schematic image import failed: {why}"))??;
    with_workspace(&state, |ws| {
        ws.adopt_import(&owner, name.to_owned(), document)
    })
}
