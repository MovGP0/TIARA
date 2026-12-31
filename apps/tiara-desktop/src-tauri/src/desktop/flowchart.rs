//! Native file actions use the session and revision that launched them.
//! Embedded sessions also verify circuit identity and selection at apply time.
use super::{EditorState, ExitPending, library_files, with_workspace};
use session::{Picker, Session};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;
use wire::{Request, View};

mod session;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
mod wire;

#[derive(Default)]
pub(super) struct Store(pub Mutex<Option<Session>>);

impl Picker {
    async fn choose<R: tauri::Runtime>(self, window: &tauri::Window<R>) -> Option<PathBuf> {
        #[cfg(all(test, feature = "ipc-tests"))]
        if let Some(paths) = window.try_state::<tests::Paths>() {
            return paths.choose();
        }
        let dialog = rfd::AsyncFileDialog::new().set_parent(window);
        let file = match self {
            Self::Open => {
                dialog
                    .set_title("Open Flowchart")
                    .add_filter("TINA flowchart", &["tfc"])
                    .pick_file()
                    .await
            }
            Self::Save(name, ext) => {
                dialog
                    .set_title(if ext == "tfc" {
                        "Save Flowchart"
                    } else {
                        "Export PIC firmware"
                    })
                    .set_file_name(name)
                    .add_filter(ext.to_ascii_uppercase(), &[ext])
                    .save_file()
                    .await
            }
        };
        file.map(|file| file.path().to_owned())
    }
}

fn owner<R: tauri::Runtime>(window: &tauri::Window<R>) -> Result<(), String> {
    if window.label() != "main" {
        return Err("Use the main Flowchart Editor tab.".into());
    }
    Ok(())
}

#[tauri::command]
pub(super) async fn flowchart<R: tauri::Runtime>(
    window: tauri::Window<R>,
    request: Request,
) -> Result<Option<View>, String> {
    owner(&window)?;
    let picker = window
        .state::<Store>()
        .picker(&window.state::<ExitPending>(), &request)?;
    let path = if let Some(dialog) = picker {
        let Some(path) = dialog.choose(&window).await else {
            return Ok(None);
        };
        Some(path)
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || {
        window.state::<Store>().dispatch(
            &window.state::<ExitPending>(),
            &request,
            path,
            &window.state::<Mutex<crate::Workspace>>(),
        )
    })
    .await
    .map_err(|why| format!("Flowchart worker failed. {why}"))?
}

#[tauri::command(async)]
pub(super) fn set_flowchart_draft<R: tauri::Runtime>(
    window: tauri::Window<R>,
    session: String,
    dirty: bool,
) -> Result<(), String> {
    owner(&window)?;
    window
        .state::<Store>()
        .draft(&window.state::<ExitPending>(), &session, dirty)
}
