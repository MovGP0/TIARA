use super::{EditorState, with_editor, with_snapshot};
use crate::editor::{Snapshot, design_tool::Dialog};
use tiara_circuit::schematic_document::design::{DesignPreview, DesignProcedure};

#[tauri::command]
pub fn design_tool_open(
    state: EditorState<'_>,
    interpreter: tauri::State<'_, super::interpreter::Session>,
) -> Result<Dialog, String> {
    with_editor(&state, |editor| {
        let dialog = editor.open_design_tool()?;
        editor.set_design_format(interpreter.design_format()?);
        Ok(dialog)
    })
}

#[tauri::command]
pub fn design_tool_preview(
    state: EditorState<'_>,
    owner: String,
    procedure: DesignProcedure,
) -> Result<DesignPreview, String> {
    with_editor(&state, |editor| {
        editor.preview_design_tool(&owner, procedure)
    })
}

#[tauri::command]
pub fn design_tool_apply(
    state: EditorState<'_>,
    owner: String,
    procedure: DesignProcedure,
    run: bool,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| {
        editor.apply_design_tool(&owner, procedure, run)
    })
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
