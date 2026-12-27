use super::ExitPending;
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
    state.handle(action, true)
}

#[tauri::command]
pub fn help_analysis_mode(
    state: State<'_, Mutex<AnalysisModeState>>,
    exiting: State<'_, ExitPending>,
    session: String,
    revision: u64,
) -> Result<(), String> {
    let state = state
        .lock()
        .map_err(|_| "The Analysis Mode Selection lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    let context = state.help_context(&session, revision)?;
    // Keep the modal owner reserved until the wiki request is dispatched.
    let result = crate::help::show_context(Some(context));
    drop(state);
    result
}
