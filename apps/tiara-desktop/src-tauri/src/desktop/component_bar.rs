//! File dialogs run unlocked. The session, document and inventory are
//! rechecked on the worker after a picker returns.
use super::{ComponentLibrary, ExitPending, Mutex, Ordering, with_workspace};
use crate::library::component_bar::{Reply, Request, Store};
use tauri::Manager;

#[tauri::command]
pub(super) async fn component_bar<R: tauri::Runtime>(
    window: tauri::Window<R>,
    action: Request,
) -> Result<Reply, String> {
    fn lock_error<T>(_: std::sync::PoisonError<T>) -> String {
        "The component bar editor lock failed.".to_owned()
    }
    let browse = window
        .state::<Mutex<Store>>()
        .lock()
        .map_err(lock_error)?
        .wants_macro(&action)?;
    let path = if browse {
        rfd::AsyncFileDialog::new()
            .set_parent(&window)
            .set_title("Select an installed MACROLIB macro")
            .add_filter("TINA macro", &["tsm"])
            .pick_file()
            .await
            .map(|file| file.path().to_owned())
    } else {
        None
    };
    tauri::async_runtime::spawn_blocking(move || {
        let state = window.state::<Mutex<Store>>();
        let mut store = state.lock().map_err(lock_error)?;
        if window.state::<ExitPending>().0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        let inventory = window.state::<Mutex<ComponentLibrary>>();
        let mut library = inventory
            .lock()
            .map_err(|_| "The component library lock failed.")?;
        let reply = with_workspace(&window.state(), |workspace| {
            store.dispatch(action, &mut library, workspace, path.as_deref())
        });
        drop(library);
        drop(store);
        reply
    })
    .await
    .map_err(|why| format!("Component bar worker failed: {why}"))?
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
