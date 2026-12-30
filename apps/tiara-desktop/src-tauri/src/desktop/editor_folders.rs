//! The environment dialog exposes only the four application folders.
//! The webview can request an action by folder ID, never by supplying a path.
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tiara_formats::application_paths::catalogue_directory;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Folders {
    settings: String,
    private_catalog: String,
    shared_catalog: String,
    temporary: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Folder {
    Settings,
    PrivateCatalog,
    SharedCatalog,
    Temporary,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Action {
    Copy,
    Open,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    folder: Folder,
    action: Action,
}

fn display(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return String::new();
    }
    std::path::absolute(path)
        .ok()
        .and_then(|path| path.into_os_string().into_string().ok())
        .unwrap_or_default()
}

impl Folders {
    pub(super) fn new(settings_file: &Path, installation: Option<&Path>, temporary: &Path) -> Self {
        let settings = settings_file
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        Self {
            settings: display(settings),
            private_catalog: display(&catalogue_directory(settings)),
            shared_catalog: installation.map_or_default(display),
            temporary: display(temporary),
        }
    }

    fn perform(
        &self,
        request: Request,
        copy: impl FnOnce(&str) -> Result<(), String>,
        open: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let value = match request.folder {
            Folder::Settings => &self.settings,
            Folder::PrivateCatalog => &self.private_catalog,
            Folder::SharedCatalog => &self.shared_catalog,
            Folder::Temporary => &self.temporary,
        };
        if value.is_empty() {
            return Ok(());
        }
        match request.action {
            Action::Copy => copy(value),
            Action::Open => {
                let folder = Path::new(value);
                if !folder.is_dir() {
                    return Err("This folder is unavailable or has not been created yet.".into());
                }
                open(folder)
            }
        }
    }
}

#[tauri::command]
pub(super) fn editor_folders(folders: tauri::State<'_, Folders>) -> Folders {
    folders.inner().clone()
}

#[tauri::command]
pub(super) async fn editor_folder_action<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    folders: tauri::State<'_, Folders>,
    request: Request,
) -> Result<(), String> {
    let folders = folders.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        folders.perform(
            request,
            |value| {
                app.clipboard()
                    .write_text(value.to_owned())
                    .map_err(|why| format!("Could not copy the path: {why}"))
            },
            open_folder,
        )
    })
    .await
    .map_err(|why| why.to_string())?
}

fn open_folder(path: &Path) -> Result<(), String> {
    let manager = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut child = std::process::Command::new(manager)
        .arg(path)
        .spawn()
        .map_err(|why| format!("Could not open the folder: {why}"))?;
    tauri::async_runtime::spawn_blocking(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests;
