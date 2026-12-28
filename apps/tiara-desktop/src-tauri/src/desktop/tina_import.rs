use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::State;
use tiara_core::tina_migration::{
    ImportDestination, Installation, InstallationPick, MigrationHost, StandardMigrationHost,
    check_installation_folder, import_missing_files, standard_installations,
};

use crate::tina_import::{self, Action, Reply};

async fn browse_installation(
    current: &Path,
    mut pick: impl AsyncFnMut() -> Option<PathBuf>,
) -> Result<Option<Installation>, String> {
    while let Some(folder) = pick().await {
        let current = current.to_owned();
        let choice = tauri::async_runtime::spawn_blocking(move || {
            check_installation_folder(&folder, &current)
        })
        .await
        .map_err(|error| error.to_string())?;
        match choice {
            InstallationPick::Retry => {}
            InstallationPick::AlreadyCurrent => break,
            InstallationPick::Chosen(installation) => return Ok(Some(installation)),
        }
    }
    Ok(None)
}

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
            let result = browse_installation(&current, async || {
                rfd::AsyncFileDialog::new()
                    .set_title("Select an earlier TINA installation")
                    .pick_folder()
                    .await
                    .map(|selected| selected.path().to_owned())
            })
            .await;
            match result {
                Ok(installation) => lock()?.finish_browse(session, installation),
                Err(error) => {
                    lock()?.finish_browse(session, None)?;
                    Err(error)
                }
            }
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

#[cfg(test)]
mod tests;
