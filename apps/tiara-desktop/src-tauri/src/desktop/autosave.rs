//! Native timer and recovery commands. The webview gets opaque IDs, never
//! authority to supply an input or destination path.
use super::{ExitPending, Mutex, Ordering, SchematicEditorOptions, Workspace, pcb_design};
use history::{Entry, History, Kind};
use serde::Serialize;
use tauri::{Emitter, Manager};

mod history;
#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
mod timer;

pub(super) struct Store {
    history: Mutex<History>,
    timer: timer::Timer,
}

impl Store {
    #[cfg(all(test, feature = "ipc-tests"))]
    pub(super) fn for_test(
        root: &std::path::Path,
        prefs: &crate::EditorPreferences,
    ) -> std::io::Result<Self> {
        Ok(Self {
            history: Mutex::new(History::new(root.join("history"))),
            timer: timer::Timer::start(&prefs.schematic_options(), |_| {})?,
        })
    }

    pub(super) fn reset(&self, options: &SchematicEditorOptions) {
        self.timer.reset(options);
    }
    pub(super) fn finish(&self) {
        self.timer.stop();
        if let Ok(mut history) = self.history.lock() {
            history.finish();
        }
    }
}

pub(super) fn initialize(
    app: &tauri::App,
    options: &SchematicEditorOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    let root = app.path().app_local_data_dir()?.join("autosaves-v1");
    let handle = app.handle().clone();
    let timer = timer::Timer::start(options, move |depth| {
        if let Err(why) = capture(&handle, depth) {
            let _ = handle.emit("tiara:autosave-error", why);
        }
    })?;
    app.manage(Store {
        history: Mutex::new(History::new(root)),
        timer,
    });
    Ok(())
}

fn capture<R: tauri::Runtime>(app: &tauri::AppHandle<R>, depth: usize) -> Result<(), String> {
    let exiting = app.state::<ExitPending>();
    if exiting.0.load(Ordering::Acquire) {
        return Ok(());
    }
    // Acquire the PCB and workspace separately and release both before I/O.
    let board = app.state::<pcb_design::Store>().autosave_board();
    let mut copies = app.state::<Mutex<Workspace>>().lock().map_or_else(
        |_| vec![Err("The document lock failed.".into())],
        |workspace| workspace.autosave_schematics(),
    );
    if let Some(copy) = board.transpose() {
        copies.push(copy);
    }
    if copies.is_empty() || exiting.0.load(Ordering::Acquire) {
        return Ok(());
    }
    let store = app.state::<Store>();
    let mut history = store
        .history
        .lock()
        .map_err(|_| "The recovery lock failed.")?;
    let errors: Vec<_> = copies
        .into_iter()
        .filter_map(|copy| {
            copy.and_then(|(path, data)| {
                history
                    .save(&path, &data, depth)
                    .map_err(|why| format!("{}: {why}", path.display()))
            })
            .err()
        })
        .collect();
    drop(history);
    if errors.is_empty() {
        Ok(())
    } else {
        Err(format!("Autosave failed. {}", errors.join("\n")))
    }
}

#[tauri::command]
pub(super) async fn autosave_history<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Vec<Entry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Store>()
            .history
            .lock()
            .map_err(|_| "The recovery lock failed.")?
            .entries()
    })
    .await
    .map_err(|why| why.to_string())?
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Recovered {
    Schematic { document: Box<crate::Snapshot> },
    Board { board: Box<pcb_design::View> },
}

#[tauri::command]
pub(super) async fn recover_autosave<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    id: String,
    owner: String,
) -> Result<Recovered, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (kind, source, bytes) = app
            .state::<Store>()
            .history
            .lock()
            .map_err(|_| "The recovery lock failed.")?
            .read(&id)?;
        let workspace = app.state::<Mutex<Workspace>>();
        let pcb = app.state::<pcb_design::Store>();
        if app.state::<ExitPending>().0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        match kind {
            Kind::Schematic => {
                let board = pcb.0.lock().map_err(|_| "The PCB design lock failed.")?;
                if board.is_some() {
                    return Err("Finish PCB Design before recovering a schematic.".into());
                }
                let mut ws = workspace.lock().map_err(|_| "The document lock failed.")?;
                if ws.active().interactive_owner() != owner || ws.interactive_status().busy {
                    return Err("The active schematic changed or is busy. Retry recovery.".into());
                }
                let document = ws.recover_schematic(&source, &bytes)?;
                drop(ws);
                drop(board);
                Ok(Recovered::Schematic {
                    document: Box::new(document),
                })
            }
            Kind::Board => {
                let board = pcb.recover_board(&source, &bytes, &workspace, &owner)?;
                Ok(Recovered::Board {
                    board: Box::new(board),
                })
            }
        }
    })
    .await
    .map_err(|why| why.to_string())?
}
