//! Tools > Logic Design. The dialog owns its input. Only explicit acceptance
//! adds a document, independent of the currently selected schematic.
use super::{EditorState, with_workspace};
use crate::editor::Snapshot;
use tiara_core::logic_design::{Analysis, analyze, verified_draft};

#[tauri::command]
pub async fn analyze_logic_design(variables: u8, expression: String) -> Result<Analysis, String> {
    tauri::async_runtime::spawn_blocking(move || analyze(variables, &expression))
        .await
        .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn create_logic_schematic(
    state: EditorState<'_>,
    variables: u8,
    expression: String,
) -> Result<Snapshot, String> {
    let draft =
        tauri::async_runtime::spawn_blocking(move || verified_draft(variables, &expression))
            .await
            .map_err(|why| why.to_string())??;
    with_workspace(&state, |workspace| Ok(workspace.new_generated_draft(draft)))
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
