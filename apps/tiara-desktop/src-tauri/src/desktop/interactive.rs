use super::{
    EditorState, LibraryState, PreferenceState, result_defaults, with_library, with_workspace,
};
use crate::{InteractiveJob, InteractiveStatus};
use tiara_simulation::interactive::Mode;

#[tauri::command]
pub(super) fn interactive_status(state: EditorState<'_>) -> Result<InteractiveStatus, String> {
    with_workspace(&state, |workspace| Ok(workspace.interactive_status()))
}

#[tauri::command]
pub(super) fn interactive_mode(
    state: EditorState<'_>,
    mode: Mode,
    owner: String,
    epoch: String,
) -> Result<InteractiveStatus, String> {
    with_workspace(&state, |workspace| {
        Ok(workspace.select_interactive_mode_owned(&owner, &epoch, mode))
    })
}

#[tauri::command]
pub(super) fn interactive_stop(
    state: EditorState<'_>,
    owner: String,
    epoch: String,
) -> Result<InteractiveStatus, String> {
    with_workspace(&state, |workspace| {
        Ok(workspace.stop_interactive_owned(&owner, &epoch))
    })
}

#[tauri::command]
pub(super) async fn interactive_start(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    preferences: PreferenceState<'_>,
    owner: String,
    epoch: String,
) -> Result<InteractiveStatus, String> {
    let width = result_defaults(preferences)?.curve_width;
    let job = with_library(&library, |library| {
        with_workspace(&state, |workspace| {
            workspace.begin_interactive_owned(&owner, &epoch, library, width)
        })
    })?;
    complete(&state, job).await
}

#[tauri::command]
pub(super) async fn interactive_tick(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    session: String,
) -> Result<InteractiveStatus, String> {
    let job = with_library(&library, |library| {
        with_workspace(&state, |workspace| {
            workspace.prepare_interactive_tick(&session, library)
        })
    })?;
    complete(&state, job).await
}

pub(super) async fn complete(
    state: &EditorState<'_>,
    job: Option<InteractiveJob>,
) -> Result<InteractiveStatus, String> {
    let Some(job) = job else {
        return with_workspace(state, |workspace| Ok(workspace.interactive_status()));
    };
    let ticket = job.ticket();
    let completed = tauri::async_runtime::spawn_blocking(move || job.execute()).await;
    with_workspace(state, |workspace| match completed {
        Ok(completed) => workspace.finish_interactive(completed),
        Err(reason) => {
            workspace.fail_interactive(ticket, &reason.to_string());
            Ok(workspace.interactive_status())
        }
    })
}
