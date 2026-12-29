//! The webview can request a file picker and submit selected row IDs.
//! Paths, incoming block definitions and the working draft stay in Rust.

use super::{EditorState, with_workspace};
use crate::editor::reconciliation::{Review, Selected};

#[tauri::command]
pub fn begin_reconciliation(state: EditorState<'_>, owner: String) -> Result<Review, String> {
    with_workspace(&state, |workspace| workspace.begin_reconciliation(&owner))
}

#[tauri::command]
pub async fn pick_reconciliation(
    state: EditorState<'_>,
    token: String,
) -> Result<Option<Review>, String> {
    with_workspace(&state, |workspace| workspace.check_reconciliation(&token))?;
    let format = tiara_core::macro_file::FORMAT;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Select a schematic to compare")
        .add_filter(format.name, format.extensions)
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let source = tauri::async_runtime::spawn_blocking(move || Selected::read(file.path()))
        .await
        .map_err(|why| why.to_string())??;
    with_workspace(&state, |workspace| {
        workspace.pick_reconciliation(&token, source)
    })
    .map(Some)
}

#[tauri::command]
pub fn stage_reconciliation(
    state: EditorState<'_>,
    token: String,
    ids: Vec<u32>,
) -> Result<Review, String> {
    with_workspace(&state, |workspace| {
        workspace.stage_reconciliation(&token, &ids)
    })
}

#[tauri::command]
pub fn commit_reconciliation(
    state: EditorState<'_>,
    token: String,
) -> Result<crate::Snapshot, String> {
    with_workspace(&state, |workspace| workspace.commit_reconciliation(&token))
}

#[tauri::command]
pub fn discard_reconciliation(state: EditorState<'_>, token: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.discard_reconciliation(&token);
        Ok(())
    })
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
