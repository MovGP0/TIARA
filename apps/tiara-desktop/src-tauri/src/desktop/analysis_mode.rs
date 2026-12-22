use super::{EditorPreferenceState, ExitPending, editor_language};
use crate::{AnalysisModeAction, AnalysisModeInfo, AnalysisModeState};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use tauri::State;

#[tauri::command]
pub fn analysis_mode_dialog(
    state: State<'_, Mutex<AnalysisModeState>>,
    exiting: State<'_, ExitPending>,
    action: AnalysisModeAction,
) -> Result<Option<AnalysisModeInfo>, String> {
    let mut state = state
        .lock()
        .map_err(|_| "The Analysis Mode Selection lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    state.handle(
        action,
        cfg!(target_os = "windows") && crate::help::file().is_some(),
    )
}

#[tauri::command]
pub fn help_analysis_mode(
    state: State<'_, Mutex<AnalysisModeState>>,
    preferences: EditorPreferenceState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
    revision: u64,
) -> Result<(), String> {
    let language = editor_language(preferences)?;
    let state = state
        .lock()
        .map_err(|_| "The Analysis Mode Selection lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    let context = state.help_context(&session, revision)?;
    // Keep the modal owner reserved until the viewer request is dispatched.
    let result = crate::help::show_context(&language, Some(context));
    drop(state);
    result
}
