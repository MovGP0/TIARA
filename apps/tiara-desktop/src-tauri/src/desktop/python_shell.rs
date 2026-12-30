//! Tools / Python Shell. Only an explicit Run or terminal submission starts
//! user code. Opening or placing a note never runs its contents.
use super::{EditorState, ExitPending, Snapshot, with_editor, with_snapshot};
use serde::Serialize;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use tauri::{Emitter, State};
use tiara_circuit::schematic_document::{Note, Point};
use tiara_core::python_shell::{FontSettings, PythonMode};

mod files;
mod runner;

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

const EXPIRED: &str = "The Python Shell session is closed.";
const SOURCE_LIMIT: usize = 1024 * 1024;
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub(super) struct Store {
    slot: Mutex<Option<Arc<Session>>>,
    generation: AtomicU64,
}

struct Session {
    token: String,
    owner: String,
    original: Option<Note>,
    interpreter: runner::Interpreter,
    file: Mutex<files::Document>,
    busy: AtomicBool,
    cancel: AtomicBool,
}

#[derive(Serialize)]
pub(super) struct Opened {
    session: String,
    path: String,
    version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    script: Option<Script>,
}

#[derive(Serialize)]
struct Script {
    text: String,
    font: FontSettings,
}

impl Script {
    fn from_note(note: &Note) -> Self {
        let font = note
            .text_appearance()
            .properties
            .map_or_else(FontSettings::default, |style| FontSettings {
                family: style.font_family,
                size: f32::from(u16::try_from(style.font_size).unwrap_or(12)) / 0.75,
                bold: style.font_style & 1 != 0,
                italic: style.font_style & 2 != 0,
            });
        Self {
            text: note.text.clone(),
            font,
        }
    }
}

struct Operation(Arc<Session>);

impl Drop for Operation {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::Release);
    }
}

impl Store {
    pub(super) fn check_open(&self) -> Result<(), String> {
        if self.slot.lock().map_err(|_| EXPIRED)?.is_some() {
            Ok(())
        } else {
            Err(EXPIRED.into())
        }
    }

    fn get(&self, token: &str) -> Result<Arc<Session>, String> {
        self.slot
            .lock()
            .map_err(|_| EXPIRED)?
            .as_ref()
            .filter(|s| s.token == token)
            .cloned()
            .ok_or_else(|| EXPIRED.into())
    }

    fn begin(&self, token: &str) -> Result<Operation, String> {
        let session = self.get(token)?;
        if session.busy.swap(true, Ordering::AcqRel) {
            return Err("The Python Shell is busy.".into());
        }
        let guard = Operation(session);
        guard.0.cancel.store(false, Ordering::Release);
        self.get(token)?;
        Ok(guard)
    }

    pub(super) fn begin_exit(&self, window: &tauri::Window, exiting: &ExitPending) -> bool {
        let Ok(slot) = self.slot.try_lock() else {
            return false;
        };
        if slot.is_some() {
            drop(slot);
            let _ = window.emit("tiara:python-close-before-exit", ());
            return false;
        }
        let start = !exiting.0.swap(true, Ordering::AcqRel);
        drop(slot);
        start
    }

    pub(super) fn reset(&self) {
        let Ok(mut slot) = self.slot.lock() else {
            return;
        };
        // Invalidate any discovery started by the previous page, too.
        self.generation.fetch_add(1, Ordering::AcqRel);
        let previous = slot.take();
        drop(slot);
        if let Some(previous) = previous {
            previous.cancel.store(true, Ordering::Release);
        }
    }
}

fn check_owner(editor: &crate::Editor, owner: &str) -> Result<(), String> {
    if editor.interactive_owner() != owner {
        return Err("The Python Shell belongs to a different schematic.".into());
    }
    Ok(())
}

#[tauri::command]
pub(super) async fn open_python_shell(
    state: EditorState<'_>,
    store: State<'_, Store>,
    exiting: State<'_, ExitPending>,
    owner: String,
    id: Option<u32>,
) -> Result<Opened, String> {
    let generation = store.generation.load(Ordering::Acquire);
    with_editor(&state, |editor| check_owner(editor, &owner))?;
    let interpreter = tauri::async_runtime::spawn_blocking(runner::discover)
        .await
        .map_err(|why| why.to_string())??;
    with_editor(&state, |editor| {
        check_owner(editor, &owner)?;
        let original = id
            .map(|id| {
                editor
                    .python_script(id)
                    .cloned()
                    .ok_or("Select a Python script on this schematic.")
            })
            .transpose()?;
        let mut slot = store.slot.lock().map_err(|_| EXPIRED)?;
        if generation != store.generation.load(Ordering::Acquire) {
            return Err(EXPIRED.into());
        }
        if exiting.0.load(Ordering::Acquire) || slot.is_some() {
            return Err("Close the current Python Shell or finish closing TIARA first.".into());
        }
        let opened = Opened {
            session: format!("python-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            path: interpreter.path.display().to_string(),
            version: interpreter.version.clone(),
            script: original.as_ref().map(Script::from_note),
        };
        *slot = Some(Arc::new(Session {
            token: opened.session.clone(),
            owner,
            original,
            interpreter,
            file: Mutex::default(),
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        }));
        drop(slot);
        Ok(opened)
    })
}

#[tauri::command]
pub(super) fn close_python_shell(store: State<'_, Store>, session: String) -> Result<(), String> {
    let mut slot = store.slot.lock().map_err(|_| EXPIRED)?;
    if slot.as_ref().is_some_and(|s| s.token == session)
        && let Some(previous) = slot.take()
    {
        previous.cancel.store(true, Ordering::Release);
    }
    drop(slot);
    Ok(())
}

#[tauri::command]
pub(super) fn python_shell_stop(store: State<'_, Store>, session: String) -> Result<(), String> {
    store.get(&session)?.cancel.store(true, Ordering::Release);
    Ok(())
}

#[tauri::command]
pub(super) async fn python_shell_run(
    store: State<'_, Store>,
    session: String,
    mode: PythonMode,
    source: String,
    prompt: bool,
) -> Result<runner::Report, String> {
    if source.len() > SOURCE_LIMIT {
        return Err("The Python Shell source exceeds 1 MiB.".into());
    }
    let guard = store.begin(&session)?;
    tauri::async_runtime::spawn_blocking(move || {
        runner::execute(&guard.0.interpreter, mode, source, prompt, &guard.0.cancel)
    })
    .await
    .map_err(|why| why.to_string())?
}

#[tauri::command]
pub(super) async fn python_shell_file(
    store: State<'_, Store>,
    session: String,
    mode: PythonMode,
    action: files::Action,
    text: String,
) -> Result<Option<files::Reply>, String> {
    let guard = store.begin(&session)?;
    let selection = files::choose(&guard.0, mode, action).await?;
    let Some(path) = selection else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let mut document = guard.0.file.lock().map_err(|_| EXPIRED)?;
        if guard.0.cancel.load(Ordering::Acquire) {
            return Err(EXPIRED.into());
        }
        document.perform(mode, action, &path, &text).map(Some)
    })
    .await
    .map_err(|why| why.to_string())?
}

#[tauri::command]
pub(super) fn python_shell_place(
    state: EditorState<'_>,
    store: State<'_, Store>,
    session: String,
    text: String,
    at: Point,
    font: FontSettings,
) -> Result<Snapshot, String> {
    let guard = store.begin(&session)?;
    with_snapshot(&state, |editor| {
        check_owner(editor, &guard.0.owner)?;
        if guard.0.cancel.load(Ordering::Acquire) {
            return Err(EXPIRED.into());
        }
        if let Some(note) = &guard.0.original {
            if editor.python_script(note.id.number()) != Some(note) {
                return Err("The Python script changed while the shell was open.".into());
            }
            editor.replace_python_script(note.id.number(), &text, &font)
        } else {
            editor.place_python_script(&text, at, &font)
        }
    })
}
