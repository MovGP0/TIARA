//! Desktop windows are disposable views. The workspace still owns every
//! circuit, undo stack, save checkpoint and unsaved-document prompt.
use super::{
    EditorPreferenceState, EditorState, ExitPending, auto_wire, python_shell, save_destination,
    with_workspace,
};
use crate::{Edit, Snapshot};
use std::sync::atomic::Ordering;
use tauri::{
    AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent, ipc::Invoke,
};

const PREFIX: &str = "dock-";
const MAIN: &str = "main";
const PYTHON: &str = "python";
const WRONG_PANE: &str = "This editor window belongs to a different tab.";

mod instruments;
pub(super) use instruments::*;
mod panels;
pub(super) use panels::PanelWindows;

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;

/// Tauri supplies a string at the IPC boundary. Only recognized commands
/// reach the exhaustive window policy below.
#[derive(Debug, serde::Deserialize)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(rename_all = "snake_case")]
enum DockCommand {
    DockOpen,
    DockDone,
    DockSnapshot,
    DockEdit,
    DockSave,
    InstrumentMessage,
    PreviewSchematicRoute,
    AutoWire,
}

impl DockCommand {
    fn parse(name: &str) -> Option<Self> {
        use serde::de::value::{Error, StrDeserializer};
        serde::Deserialize::deserialize(StrDeserializer::<Error>::new(name)).ok()
    }

    fn allowed_in_child(&self, id: &str) -> bool {
        match self {
            Self::DockOpen => false,
            Self::DockDone => true,
            Self::InstrumentMessage => instruments::is_bus_window(id),
            Self::DockSnapshot
            | Self::DockEdit
            | Self::DockSave
            | Self::PreviewSchematicRoute
            | Self::AutoWire => !panels::is_panel(id) && !id.starts_with("instrument-"),
        }
    }
}

// Main-window commands usually operate on the active circuit. A detached
// editor must never accidentally invoke one of them against a different tab.
pub(super) fn dispatch<R: Runtime>(
    invoke: Invoke<R>,
    next: impl FnOnce(Invoke<R>) -> bool,
) -> bool {
    if let Some(id) = invoke.message.webview_ref().label().strip_prefix(PREFIX)
        && !DockCommand::parse(invoke.message.command())
            .is_some_and(|command| command.allowed_in_child(id))
    {
        invoke.resolver.reject(WRONG_PANE);
        return true;
    }
    next(invoke)
}

fn check_target(label: &str, id: &str) -> Result<(), String> {
    if label == MAIN || label.strip_prefix(PREFIX) == Some(id) {
        Ok(())
    } else {
        Err(WRONG_PANE.into())
    }
}

fn check_document<R: Runtime>(window: &WebviewWindow<R>, id: &str) -> Result<(), String> {
    if let Some(group) = window.label().strip_prefix(PREFIX)
        && group.starts_with("editor-")
        && window.state::<InstrumentWindows>().owns(group, id)
    {
        return Ok(());
    }
    check_target(window.label(), id)
}

fn check_exit(exiting: &ExitPending) -> Result<(), String> {
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    Ok(())
}

pub(super) fn child_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) -> bool {
    let Some(id) = window.label().strip_prefix(PREFIX) else {
        return false;
    };
    if panels::is_panel(id) {
        match event {
            WindowEvent::CloseRequested { api, .. } => {
                // A failed startup has no JS listener. Let the OS close that
                // window normally and keep the original session in the host.
                if panels::request_return(window, id) {
                    api.prevent_close();
                }
            }
            WindowEvent::Destroyed => window.state::<PanelWindows>().remove(id),
            _ => {}
        }
    }
    if matches!(event, WindowEvent::Destroyed) {
        if instruments::is_bus_window(id) {
            window.state::<InstrumentWindows>().remove(id);
        }
        // Both the title-bar close and Dock back return the same tab once.
        let _ = window.emit_to(MAIN, "tiara:dock-return", id);
    }
    true
}

pub(super) fn close_children<R: Runtime>(app: &AppHandle<R>) {
    for (label, view) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let _ = view.destroy();
        }
    }
}

// WebView2 window creation must run outside the calling UI thread.
#[tauri::command(async)]
pub(super) fn dock_open<R: Runtime>(
    window: WebviewWindow<R>,
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    id: String,
    python_dock_id: Option<String>,
    panel_dock_id: Option<String>,
    panel_session: Option<String>,
) -> Result<(), String> {
    if window.label() != MAIN {
        return Err(WRONG_PANE.into());
    }
    // Validate the live owner both before and after the OS call. No path,
    // session token, script text or arbitrary URL crosses into the new view.
    let panel = panels::is_panel(&id);
    if panel && python_dock_id.is_some()
        || !panel && (panel_dock_id.is_some() || panel_session.is_some())
    {
        return Err(WRONG_PANE.into());
    }
    let title = || -> Result<String, String> {
        check_exit(&exiting)?;
        if instruments::is_bus_window(&id) {
            Ok(if id.starts_with("editor-") {
                "Editor"
            } else {
                "Tool"
            }
            .to_owned())
        } else if panel {
            panels::check_owner(&window, &id, panel_session.as_deref())
        } else if id == PYTHON {
            window.state::<python_shell::Store>().check_open()?;
            Ok("Python Shell".to_owned())
        } else {
            with_workspace(&state, |workspace| workspace.pane_title(&id))
        }
    };
    let name = title()?;
    let channel = panel_dock_id.as_deref().or(python_dock_id.as_deref());
    let url = WebviewUrl::App(pane_url(&id, channel)?.into());
    let label = format!("{PREFIX}{id}");
    if let Some(view) = window.get_webview_window(&label) {
        if panel {
            window
                .state::<PanelWindows>()
                .check(&id, channel, panel_session.as_deref())?;
        }
        view.unminimize()
            .and_then(|()| view.set_focus())
            .map_err(|why| why.to_string())?;
        return Ok(());
    }

    // Keep no workspace lock while creating a window, then recheck its owner.
    if panel {
        window
            .state::<PanelWindows>()
            .reserve(&id, channel, panel_session.as_deref())?;
    }
    if instruments::is_bus_window(&id) {
        window.state::<InstrumentWindows>().register(&id)?;
    }
    let view = WebviewWindowBuilder::new(window.app_handle(), label, url)
        .title(format!("{name} · TIARA"))
        .inner_size(1080.0, 740.0)
        .min_inner_size(480.0, 320.0)
        .disable_drag_drop_handler()
        .build()
        .map_err(|why| {
            if instruments::is_bus_window(&id) {
                window.state::<InstrumentWindows>().remove(&id);
            }
            if panel {
                window.state::<PanelWindows>().remove(&id);
            }
            why.to_string()
        })?;
    let verified = title().map(drop);
    if verified.is_err() {
        let _ = view.destroy();
    }
    verified
}

fn pane_url(id: &str, channel: Option<&str>) -> Result<String, String> {
    let mut path = format!("index.html?detached={id}");
    if id == PYTHON || panels::is_panel(id) {
        let channel = channel
            .filter(|key| {
                key.len() == 32
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            })
            .ok_or("Missing or invalid detached window identity.")?;
        path.push_str(if id == PYTHON {
            "&pythonDockId="
        } else {
            "&panelDockId="
        });
        path.push_str(channel);
    }
    Ok(path)
}

#[tauri::command]
pub(super) fn dock_snapshot<R: Runtime>(
    window: WebviewWindow<R>,
    state: EditorState<'_>,
    id: String,
    owner: Option<String>,
) -> Result<Snapshot, String> {
    check_document(&window, &id)?;
    with_workspace(&state, |workspace| {
        workspace.pane_snapshot(&id, owner.as_deref())
    })
}

pub(super) fn refresh<R: Runtime>(window: &WebviewWindow<R>, id: &str) {
    // All listeners filter on the document id. The IPC reply remains the
    // authoritative result even if the receiving window has already closed.
    let _ = window.emit("tiara:dock-refresh", id);
}

#[tauri::command]
pub(super) fn preview_schematic_route<R: Runtime>(
    window: WebviewWindow<R>,
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    id: String,
    owner: String,
    edit: Edit,
) -> Result<crate::editor::RoutePreview, String> {
    check_document(&window, &id)?;
    let automatic = auto_wire(preferences)?;
    with_workspace(&state, |workspace| {
        workspace.preview_route(&id, &owner, &edit, automatic)
    })
}

#[tauri::command]
pub(super) fn dock_edit<R: Runtime>(
    window: WebviewWindow<R>,
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    exiting: State<'_, ExitPending>,
    id: String,
    owner: Option<String>,
    edit: Edit,
) -> Result<Snapshot, String> {
    check_document(&window, &id)?;
    let automatic = edit.routes_wires() && auto_wire(preferences)?;
    let snapshot = with_workspace(&state, |workspace| {
        check_exit(&exiting)?;
        workspace.edit_pane(&id, owner.as_deref(), edit, automatic)
    })?;
    refresh(&window, &id);
    Ok(snapshot)
}

#[tauri::command]
pub(super) async fn dock_save<R: Runtime>(
    window: WebviewWindow<R>,
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    id: String,
    owner: Option<String>,
    save_as: Option<bool>,
) -> Result<Snapshot, String> {
    check_document(&window, &id)?;
    let prepared = with_workspace(&state, |workspace| {
        check_exit(&exiting)?;
        workspace.prepare_pane_save(&id, owner.as_deref())
    })?;
    let path = if let Some(path) = prepared.path().filter(|_| !save_as.unwrap_or_default()) {
        Some(path.to_owned())
    } else {
        save_destination(&prepared).await
    };
    let snapshot = with_workspace(&state, |workspace| {
        check_exit(&exiting)?;
        if let Some(path) = path.as_deref() {
            if window.get_webview_window(window.label()).is_none() {
                return Err("The saving window was closed.".into());
            }
            workspace.finish_save(&prepared, Some(path))?;
        }
        workspace.pane_snapshot(&id, None)
    })?;
    if path.is_some() {
        refresh(&window, &id);
    }
    Ok(snapshot)
}

#[tauri::command(async)]
pub(super) fn dock_done<R: Runtime>(
    window: WebviewWindow<R>,
    id: String,
    panel_dock_id: Option<String>,
    ready: Option<bool>,
) -> Result<(), String> {
    check_target(window.label(), &id)?;
    if panels::is_panel(&id) {
        return panels::done(
            &window,
            &id,
            panel_dock_id.as_deref(),
            ready.unwrap_or_default(),
        );
    }
    if panel_dock_id.is_some() || ready.is_some() {
        return Err(WRONG_PANE.into());
    }
    if let Some(view) = window.get_webview_window(&format!("{PREFIX}{id}")) {
        if instruments::is_bus_window(&id) {
            window.state::<InstrumentWindows>().remove(&id);
        }
        view.destroy().map_err(|why| why.to_string())?;
    }
    Ok(())
}
