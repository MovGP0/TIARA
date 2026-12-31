//! `FilterDesign1` owns a persistent input form. Checking produces only a
//! preview. A successful build adds one tab to the editor workspace.
use super::{EditorState, with_workspace};
use crate::editor::Snapshot;
use tiara_core::filter_design::{Preview, Spec, check, dtb, macro_text, verified_draft};

#[tauri::command]
pub async fn import_filter_dtb(bytes: Vec<u8>) -> Result<dtb::Filter, String> {
    tauri::async_runtime::spawn_blocking(move || dtb::read(&bytes))
        .await
        .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn export_filter_dtb(spec: Spec, original: Option<Vec<u8>>) -> Result<Vec<u8>, String> {
    tauri::async_runtime::spawn_blocking(move || dtb::write(&spec, original.as_deref()))
        .await
        .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn export_filter_macro(spec: Spec) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || macro_text(&spec))
        .await
        .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn check_filter_design(spec: Spec) -> Result<Preview, String> {
    tauri::async_runtime::spawn_blocking(move || check(&spec))
        .await
        .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn create_filter_schematic(
    state: EditorState<'_>,
    spec: Spec,
) -> Result<Snapshot, String> {
    let draft = tauri::async_runtime::spawn_blocking(move || verified_draft(&spec))
        .await
        .map_err(|why| why.to_string())??;
    with_workspace(&state, |workspace| Ok(workspace.new_generated_draft(draft)))
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
