//! Application-wide monitor window. Only the active schematic may supply its
//! channels. Solver replay never holds the workspace or library lock.
use super::{EditorState, LibraryState, with_editor, with_library};
use crate::editor::serial_monitor::{Action, Info, Monitor, Reply};
use std::io::Read;
use std::path::Path;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use tauri::State;

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

static NEXT: AtomicU64 = AtomicU64::new(1);
const CLOSED: &str = "The Serial monitor session is closed.";
const DUPLICATE: &str = "The Serial monitor is already open.";

#[derive(Default)]
pub(super) struct Store {
    current: Mutex<Option<Arc<Monitor>>>,
    generation: AtomicU64,
}

impl Store {
    pub(super) fn reset(&self) {
        if let Ok(mut slot) = self.current.lock() {
            self.generation.fetch_add(1, Ordering::AcqRel);
            *slot = None;
        }
    }

    fn session(&self, key: &str) -> Result<Arc<Monitor>, String> {
        self.current
            .lock()
            .map_err(|_| CLOSED)?
            .as_ref()
            .filter(|m| m.info().session == key)
            .cloned()
            .ok_or_else(|| CLOSED.into())
    }

    fn register(&self, monitor: Monitor, generation: u64) -> Result<Info, String> {
        let mut slot = self.current.lock().map_err(|_| CLOSED)?;
        if generation != self.generation.load(Ordering::Acquire) {
            return Err(CLOSED.into());
        }
        if slot.is_some() {
            return Err(DUPLICATE.into());
        }
        let info = monitor.info().clone();
        *slot = Some(Arc::new(monitor));
        drop(slot);
        Ok(info)
    }
}

#[tauri::command]
pub(super) async fn open_serial_monitor(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    store: State<'_, Store>,
    owner: String,
) -> Result<Info, String> {
    let generation = store.generation.load(Ordering::Acquire);
    if store.current.lock().map_err(|_| CLOSED)?.is_some() {
        return Err(DUPLICATE.into());
    }
    let source = with_library(&library, |lib| {
        with_editor(&state, |editor| editor.serial_source(lib, owner))
    })?;
    let token = format!("serial-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let monitor = tauri::async_runtime::spawn_blocking(move || source.open(token))
        .await
        .map_err(|why| why.to_string())?;
    with_editor(&state, |editor| {
        monitor.verify(editor)?;
        store.register(monitor, generation)
    })
}

#[tauri::command]
pub(super) fn close_serial_monitor(store: State<'_, Store>, session: String) -> Result<(), String> {
    let mut slot = store.current.lock().map_err(|_| CLOSED)?;
    if slot.as_ref().is_some_and(|m| m.info().session == session) {
        *slot = None;
    }
    drop(slot);
    Ok(())
}

#[tauri::command]
pub(super) async fn serial_monitor_action(
    state: EditorState<'_>,
    store: State<'_, Store>,
    session: String,
    action: Action,
) -> Result<Reply, String> {
    if let Action::Sequence { sequence } = action {
        return with_editor(&state, |editor| {
            store.session(&session)?.apply_sequence(editor, sequence)
        });
    }
    let monitor = store.session(&session)?;
    let settings = with_editor(&state, |editor| {
        if let Err(why) = monitor.verify(editor) {
            return Ok(Err(why));
        }
        monitor.settings(editor, &action).map(Ok)
    })?;
    let settings = match settings {
        Err(why) => return Ok(Reply::lost(why)),
        Ok(settings) => settings,
    };
    if matches!(action, Action::Poll | Action::Disconnect) {
        return monitor.action(action, &settings);
    }
    let reply = tauri::async_runtime::spawn_blocking(move || monitor.action(action, &settings))
        .await
        .map_err(|why| why.to_string())??;
    let current = store.session(&session)?;
    Ok(with_editor(&state, |editor| current.verify(editor)).map_or_else(Reply::lost, |()| reply))
}

fn read_sequence(path: &Path) -> Result<String, String> {
    const LIMIT: u64 = 256 * 1024;
    let file = std::fs::File::open(path).map_err(|why| why.to_string())?;
    if !file.metadata().is_ok_and(|info| info.is_file()) {
        return Err("Choose a regular sequence file.".into());
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| why.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Sequence file exceeds 256 KiB.".into());
    }
    let text = std::str::from_utf8(&bytes).map_or_else(
        |_| {
            encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(&bytes)
                .0
        },
        std::borrow::Cow::Borrowed,
    );
    Ok(text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n"))
}

#[tauri::command]
pub(super) async fn load_serial_sequence(
    state: EditorState<'_>,
    store: State<'_, Store>,
    session: String,
) -> Result<Option<String>, String> {
    let monitor = store.session(&session)?;
    with_editor(&state, |editor| monitor.verify(editor))?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Timed sequence", &["txt", "csv"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let text = tauri::async_runtime::spawn_blocking(move || read_sequence(file.path()))
        .await
        .map_err(|why| why.to_string())??;
    store.session(&session)?;
    with_editor(&state, |editor| monitor.verify(editor))?;
    Ok(Some(text))
}
