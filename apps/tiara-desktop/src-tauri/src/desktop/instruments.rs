use super::{EditorState, LibraryState, with_library, with_workspace};
use crate::editor::instrument_ipc::{Action, ReadJob, Reply};
use tiara_instrument_multimeter::characteristics::{Curve, Request, trace};

/// This isolated fixture never drives or mutates a schematic terminal.
#[tauri::command]
pub async fn multimeter_characteristics(request: Request) -> Result<Vec<Curve>, String> {
    tauri::async_runtime::spawn_blocking(move || trace(&request))
        .await
        .map_err(|why| why.to_string())?
}

#[tauri::command]
pub async fn instrument_action(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    action: Action,
) -> Result<Reply, String> {
    let job = match action {
        Action::Start {
            owner,
            revision,
            mode,
        } => {
            let setup = with_library(&library, |library| {
                with_workspace(&state, |workspace| {
                    workspace
                        .active_mut()
                        .start_instrument_command(&owner, &revision, mode, library)
                })
            })?;
            let session = setup.session();
            let result = tauri::async_runtime::spawn_blocking(move || setup.execute()).await;
            return with_workspace(&state, |workspace| {
                let editor = workspace.instrument_editor(session)?;
                match result {
                    Ok(prepared) => {
                        editor.finish_instruments(prepared)?;
                    }
                    Err(why) => {
                        editor.stop_instruments(session)?;
                        return Err(why.to_string());
                    }
                }
                Ok(editor.instrument_report(None))
            });
        }
        Action::Read { target, ticks } => with_workspace(&state, |workspace| {
            ReadJob::prepare(workspace, target, Some(&ticks))
        })?,
        Action::AdvancePower {
            target,
            instance,
            delta_ps,
        } => with_workspace(&state, |workspace| {
            ReadJob::advance_power(workspace, target, &instance, delta_ps)
        })?,
        Action::Acquire { target, instance } => with_workspace(&state, |workspace| {
            ReadJob::acquire(workspace, target, &instance)
        })?,
        Action::Measure { target } => with_workspace(&state, |workspace| {
            ReadJob::prepare(workspace, target, None)
        })?,
        other => return with_workspace(&state, |workspace| other.apply(workspace)),
    };
    let completed = tauri::async_runtime::spawn_blocking(move || job.execute())
        .await
        .map_err(|why| why.to_string())?;
    let accepted = with_workspace(&state, |workspace| completed.accept(workspace))?;
    Ok(accepted.report())
}
