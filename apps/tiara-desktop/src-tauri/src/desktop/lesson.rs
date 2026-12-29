use super::{EditorState, with_workspace};
use crate::editor::lesson::{Command, Control, Prepared, Reply};
use rfd::AsyncFileDialog;
use std::path::Path;

fn picker(folder: Option<&Path>, title: &str, extension: &str) -> AsyncFileDialog {
    let mut picker = AsyncFileDialog::new()
        .set_title(title)
        .add_filter(title, &[extension]);
    if let Some(folder) = folder {
        picker = picker.set_directory(folder);
    }
    picker
}

#[tauri::command]
pub async fn lesson(
    state: EditorState<'_>,
    owner: String,
    token: Option<String>,
    action: Command,
) -> Result<Option<Reply>, String> {
    let folder = with_workspace(&state, |workspace| {
        workspace.lesson_folder(&owner, token.as_deref(), &action)
    })?;
    if action.is_repair() {
        let job = with_workspace(&state, |workspace| {
            workspace.lesson_repair(&owner, token.as_deref(), action)
        })?;
        let prepared = tauri::async_runtime::spawn_blocking(move || job.solve())
            .await
            .map_err(|why| why.to_string())??;
        return with_workspace(&state, |workspace| {
            workspace.finish_lesson_action(&owner, token.as_deref(), prepared)
        });
    }
    if let Command::Control(Control::Interpret { source }) = action {
        let (ac, bindings) = with_workspace(&state, |workspace| {
            workspace.lesson_inputs(&owner, token.as_deref())
        })?;
        let prepared = tauri::async_runtime::spawn_blocking(move || {
            Prepared::interpret(&source, ac, &bindings)
        })
        .await
        .map_err(|why| why.to_string())??;
        return with_workspace(&state, |workspace| {
            workspace.finish_lesson_action(&owner, token.as_deref(), prepared)
        });
    }
    let base = folder.as_deref();
    let choice = match &action {
        Command::Control(Control::Browse) => {
            Some(picker(base, "Link TIARA draft", "tsm").pick_file().await)
        }
        Command::Control(Control::Load) => Some(
            picker(base, "Open task set", "tiara-exam")
                .pick_file()
                .await,
        ),
        Command::Control(Control::Save { .. }) => Some(
            picker(base, "Save task set", "tiara-exam")
                .set_file_name("Exercises.tiara-exam")
                .save_file()
                .await,
        ),
        Command::Control(Control::Export { format }) => {
            let ext = format.extension();
            Some(
                picker(base, "Export class results", ext)
                    .set_file_name(format!("Results.{ext}"))
                    .save_file()
                    .await,
            )
        }
        _ => None,
    };
    if matches!(choice, Some(None)) {
        return Ok(None);
    }
    // Reading linked files and solving troubleshooting circuits can be slow.
    // Keep the editor unlocked until the request is ready to commit.
    let prepared = tauri::async_runtime::spawn_blocking(move || {
        let chosen = choice.flatten();
        Prepared::prepare(
            action,
            folder.as_deref(),
            chosen.as_ref().map(rfd::FileHandle::path),
        )
    })
    .await
    .map_err(|why| why.to_string())??;
    with_workspace(&state, |workspace| {
        workspace.finish_lesson_action(&owner, token.as_deref(), prepared)
    })
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
