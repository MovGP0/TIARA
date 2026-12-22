use std::sync::Mutex;

use tauri::State;
use tiara_core::tina_migration::{
    ImportDestination, MigrationHost, StandardMigrationHost, import_missing_files,
    installation_from_folder, standard_installations,
};

use crate::tina_import::{self, Action, Reply};

#[tauri::command]
pub(super) async fn tina_library_import(
    state: State<'_, Mutex<tina_import::State>>,
    action: Action,
) -> Result<Reply, String> {
    let lock = || {
        state
            .lock()
            .map_err(|_| "The TINA library import lock failed.".to_owned())
    };
    match action {
        // FUN_01ca2ac0 opens frmSelectTinaFolder as the File > Import action.
        Action::Open => {
            let installations = tauri::async_runtime::spawn_blocking(standard_installations)
                .await
                .map_err(|error| error.to_string())?;
            lock()?.open(installations, ImportDestination::standard())
        }
        Action::Browse { session } => {
            let current = lock()?.start_browse(session)?;
            let mut installation = None;
            while let Some(selected) = rfd::AsyncFileDialog::new()
                .set_title("Select an earlier TINA installation")
                .pick_folder()
                .await
            {
                installation = installation_from_folder(selected.path(), &current);
                if installation.is_some() {
                    break;
                }
            }
            lock()?.finish_browse(session, installation)
        }
        Action::Import {
            session,
            selection,
            include_examples,
        } => {
            let request = lock()?.start_import(session, selection, include_examples)?;
            let result = tauri::async_runtime::spawn_blocking(move || {
                import_missing_files(&mut StandardMigrationHost, &request)
                    .map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| error.to_string())
            .and_then(std::convert::identity);
            lock()?.finish_import(session, result)
        }
        Action::Close { session, open_log } => {
            let mut dialog = lock()?;
            if open_log {
                StandardMigrationHost
                    .open_log(&dialog.log_to_open(session)?)
                    .map_err(|error| error.to_string())?;
            }
            dialog.close(session)
        }
    }
}
