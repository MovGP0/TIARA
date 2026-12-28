//! Tools > Dock Netlist Editor (mnDockNetlistEditorClick, 01c94810).
//! The menu can change before a window exists. TIARA's active workspace
//! always has a schematic. A stale sheet or shared editor cannot take over
//! its client area. The webview owns layout and keeps the editor mounted.
use super::{EditorState, ExitPending, Mutex, Ordering};
use crate::NetlistEditorState;
use tauri::State;

#[tauri::command]
pub(super) fn dock_netlist_editor(
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    workspace: EditorState<'_>,
    session: Option<String>,
    owner: String,
    docked: bool,
) -> Result<bool, String> {
    let editor = state
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    editor.check_dock_session(session.as_deref())?;
    let sheet = workspace.lock().map_err(|_| "The document lock failed.")?;
    let current = sheet.active().interactive_owner();
    drop(sheet);
    drop(editor);
    if owner != current {
        return Err("The active schematic changed. Retry docking.".into());
    }
    Ok(docked)
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
