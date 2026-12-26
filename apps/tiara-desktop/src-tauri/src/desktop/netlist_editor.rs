//! Netlist Editor commands and its native file selector.

use std::sync::Mutex;
use std::sync::atomic::Ordering;

use tauri::{Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;

use super::netlist_clipboard::text_available;
use super::{
    EditorPreferenceState, EditorState, ExitPending, editor_language, with_editor, with_workspace,
};
use crate::netlist_editor::{
    NetlistEditorAction, NetlistEditorCommand, NetlistEditorInfo, NetlistEditorState,
    NetlistSavePlan,
};

#[tauri::command]
pub async fn netlist_editor_dialog(
    app: tauri::AppHandle,
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    workspace: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    action: NetlistEditorAction,
) -> Result<Option<NetlistEditorInfo>, String> {
    if let NetlistEditorAction::Change {
        session,
        revision,
        command:
            command @ (NetlistEditorCommand::Analyze { .. }
            | NetlistEditorCommand::Erc { .. }
            | NetlistEditorCommand::Transient { .. }
            | NetlistEditorCommand::Noise { .. }
            | NetlistEditorCommand::AcTransfer { .. }
            | NetlistEditorCommand::Temperature { .. }
            | NetlistEditorCommand::DcTransfer { .. }
            | NetlistEditorCommand::DcNodalVoltages { .. }
            | NetlistEditorCommand::AcNodalVoltages { .. }),
    } = action
    {
        return run_analysis(app, state, exiting, &session, revision, command).await;
    }
    if let NetlistEditorAction::ClipboardStatus { session, revision } = action {
        let mut editor = state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        return editor.clipboard_status(&session, revision, || text_available(&app));
    }
    if let NetlistEditorAction::Change {
        session,
        revision,
        command: command @ NetlistEditorCommand::Paste { .. },
    } = action
    {
        return paste_source(app, state, exiting, &session, revision, command).await;
    }
    if let NetlistEditorAction::Change {
        session,
        revision,
        command: command @ (NetlistEditorCommand::Cut { .. } | NetlistEditorCommand::Copy { .. }),
    } = action
    {
        return write_selection(app, state, exiting, &session, revision, command).await;
    }
    if let NetlistEditorAction::Change {
        ref session,
        revision,
        command: NetlistEditorCommand::ReadOpen,
    } = action
    {
        let prepared = {
            let mut editor = state
                .lock()
                .map_err(|_| "The Netlist Editor lock failed.")?;
            if exiting.0.load(Ordering::Acquire) {
                return Err("Complete the application close question first.".into());
            }
            editor.prepare_open(session, revision)?
        };
        let result = select_and_read(&prepared.path).await;
        return state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?
            .finish_open(prepared, result);
    }
    if let NetlistEditorAction::Change {
        session,
        revision,
        command: command @ (NetlistEditorCommand::SaveAs | NetlistEditorCommand::Save),
    } = action
    {
        let plan = {
            let mut editor = state
                .lock()
                .map_err(|_| "The Netlist Editor lock failed.")?;
            if exiting.0.load(Ordering::Acquire) {
                return Err("Complete the application close question first.".into());
            }
            if matches!(command, NetlistEditorCommand::SaveAs) {
                NetlistSavePlan::SelectPath(editor.prepare_save_as(&session, revision)?)
            } else {
                editor.prepare_save(&session, revision)?
            }
        };
        return finish_file(plan, state, workspace).await;
    }
    handle_action(state, exiting, workspace, preferences, action)
}

async fn run_analysis(
    app: tauri::AppHandle,
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    session: &str,
    revision: u64,
    command: NetlistEditorCommand,
) -> Result<Option<NetlistEditorInfo>, String> {
    let rules = if matches!(command, NetlistEditorCommand::Erc { .. }) {
        Some(
            app.state::<Mutex<crate::AnalysisOptionsState>>()
                .lock()
                .map_err(|_| "The Analysis Options lock failed.")?
                .erc_options()
                .clone(),
        )
    } else {
        None
    };
    let ticket = {
        let mut editor = state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.prepare_analysis_command(session, revision, command, rules)?
    };
    // Never hold the editor or schematic lock during compilation or MNA.
    let completed = tauri::async_runtime::spawn_blocking(move || ticket.solve())
        .await
        .map_err(|why| format!("Netlist analysis worker failed. {why}"))?;
    let mut editor = state
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    editor.finish_run(completed)
}

fn handle_action(
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    workspace: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    action: NetlistEditorAction,
) -> Result<Option<NetlistEditorInfo>, String> {
    let opening = matches!(action, NetlistEditorAction::Open);
    if let NetlistEditorAction::Change {
        session,
        revision,
        command: command @ NetlistEditorCommand::ToggleWarnings,
    } = action
    {
        return change_warning_visibility(
            state,
            exiting,
            preferences,
            &session,
            revision,
            &command,
        );
    }
    let source = if opening {
        Some(with_editor(&workspace, |editor| Ok(editor.netlist()))?)
    } else {
        None
    };
    // Read preferences before taking the netlist state lock.
    let warnings_visible = if opening {
        Some(
            preferences
                .lock()
                .map_err(|_| "The editor preferences lock failed.")?
                .netlist_warnings_visible(),
        )
    } else {
        None
    };
    let language = if matches!(
        action,
        NetlistEditorAction::Change {
            command: NetlistEditorCommand::Help,
            ..
        }
    ) {
        Some(editor_language(preferences)?)
    } else {
        None
    };
    let mut editor = state
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    if let NetlistEditorAction::Change {
        session,
        revision,
        command: command @ NetlistEditorCommand::Help,
    } = action
    {
        let language = language.ok_or("The Netlist Editor help language was not supplied.")?;
        return editor.show_help(&session, revision, &command, |context| {
            crate::help::show_context(&language, Some(context))
        });
    }
    let reply = editor.handle(action, source.as_deref())?;
    if opening {
        editor.set_printer_setup_available(cfg!(target_os = "windows"));
        editor.set_print_available(cfg!(target_os = "windows"));
        editor.restore_warnings(
            warnings_visible.ok_or("The display preferences were not supplied.")?,
        );
        Ok(editor.set_help_available(cfg!(target_os = "windows") && crate::help::file().is_some()))
    } else {
        Ok(reply)
    }
}

fn change_warning_visibility(
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    preferences: EditorPreferenceState<'_>,
    session: &str,
    revision: u64,
    command: &NetlistEditorCommand,
) -> Result<Option<NetlistEditorInfo>, String> {
    // Use one lock order; retain both locks through the accepted display update.
    let mut preferences = preferences
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?;
    let mut editor = state
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    editor.toggle_warnings(session, revision, command, |visible| {
        preferences.set_netlist_warnings_visible(visible);
    })
}

async fn paste_source(
    app: tauri::AppHandle,
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    session: &str,
    revision: u64,
    command: NetlistEditorCommand,
) -> Result<Option<NetlistEditorInfo>, String> {
    let prepared = {
        let mut editor = state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.prepare_paste_command(session, revision, command)?
    };
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<NetlistEditorState>>();
        let mut editor = state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        editor.finish_paste(prepared, || {
            if !text_available(&app) {
                return Ok(None);
            }
            app.clipboard()
                .read_text()
                .map(Some)
                .map_err(|error| format!("The clipboard text could not be read: {error}"))
        })
    })
    .await
    .map_err(|error| format!("The netlist clipboard task failed: {error}"))?
}

async fn write_selection(
    app: tauri::AppHandle,
    state: State<'_, Mutex<NetlistEditorState>>,
    exiting: State<'_, ExitPending>,
    session: &str,
    revision: u64,
    command: NetlistEditorCommand,
) -> Result<Option<NetlistEditorInfo>, String> {
    let prepared = {
        let mut editor = state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        let Some(prepared) = editor.prepare_clipboard_command(session, revision, command)? else {
            return Ok(editor.exit_info());
        };
        prepared
    };
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<NetlistEditorState>>();
        let mut editor = state
            .lock()
            .map_err(|_| "The Netlist Editor lock failed.")?;
        editor.finish_clipboard_write(prepared, |payload| {
            app.clipboard()
                .write_text(payload.text.as_str())
                .map_err(|error| format!("The clipboard write failed: {error}"))
        })
    })
    .await
    .map_err(|error| format!("The netlist clipboard task failed: {error}"))?
}

async fn select_and_read(
    path: &std::path::Path,
) -> Result<Option<(std::path::PathBuf, String)>, String> {
    let mut picker =
        rfd::AsyncFileDialog::new().add_filter("Circuit netlist", &["cir", "net", "txt"]);
    if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
        picker = picker.set_directory(parent);
    }
    let Some(file) = picker.pick_file().await else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        tiara_core::netlist_viewer::read_netlist(&path)
            .map(|text| Some((path.clone(), text)))
            .map_err(|error| format!("Cannot read {}: {error}", path.display()))
    })
    .await
    .map_err(|error| format!("The netlist read task failed: {error}"))?
}

async fn finish_file(
    plan: NetlistSavePlan,
    state: State<'_, Mutex<NetlistEditorState>>,
    workspace: EditorState<'_>,
) -> Result<Option<NetlistEditorInfo>, String> {
    let (prepared, destination) = match plan {
        NetlistSavePlan::Done(info) => return Ok(info.map(|reply| *reply)),
        NetlistSavePlan::Write(prepared) => {
            let path = prepared.request.path.clone();
            (prepared, Some(path))
        }
        NetlistSavePlan::SelectPath(prepared) => {
            let destination = choose_file(&prepared.request.path).await;
            (prepared, destination)
        }
    };
    state
        .lock()
        .map_err(|_| "The Netlist Editor lock failed.")?
        .finish_save(prepared, destination.as_deref(), |request| {
            with_workspace(&workspace, |workspace| {
                workspace.write_netlist_file(&request.path, &request.text)
            })
        })
}

async fn choose_file(path: &std::path::Path) -> Option<std::path::PathBuf> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("noname.cir");
    let mut picker = rfd::AsyncFileDialog::new()
        .add_filter("Circuit netlist", &["cir", "net", "txt"])
        .set_file_name(name);
    if let Some(parent) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
        picker = picker.set_directory(parent);
    }
    picker
        .save_file()
        .await
        .map(|file| file.path().to_path_buf())
}
