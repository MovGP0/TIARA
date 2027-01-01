#![allow(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts State command arguments by value"
)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
mod altium_export;
mod analysis_mode;
mod autosave;
#[cfg(all(test, feature = "ipc-tests"))]
mod batch_simulation_ipc;
mod component_bar;
mod design_tool;
#[cfg(all(test, feature = "ipc-tests"))]
mod digital_archive_ipc;
mod docking;

#[cfg(all(test, feature = "ipc-tests"))]
const TEST_WEBVIEW_ORIGIN: &str = if cfg!(any(windows, target_os = "android")) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

mod editor_folders;
mod equation_clipboard;
mod equation_export;
#[cfg(all(test, feature = "ipc-tests"))]
mod exam_manager_ipc;
#[cfg(all(test, feature = "ipc-tests"))]
mod fault_ipc;
mod filter_design;
mod flowchart;
mod gerber;
mod graphics;
mod ibis;
pub mod instruments;
mod interactive;
mod interpreter;
mod kicad_import;
mod lesson;
mod library_files;
mod logic_design;
mod macro_wizard;
mod msjs;
mod netlist_clipboard;
mod netlist_dock;
mod netlist_editor;
mod netlist_print;
mod parts;
mod pcb_design;
mod pcb_export;
mod picture_export;
mod printer_setup;
mod proteus;
mod python_shell;
mod reconciliation;
mod result_clipboard;
mod result_export;
mod schematic_image;
mod schematic_links;
#[cfg(all(test, feature = "ipc-tests"))]
mod schematic_view_ipc;
mod schematic_xml;
mod serial_monitor;
#[cfg(all(test, feature = "ipc-tests"))]
mod speaker_ipc;
#[cfg(all(test, feature = "ipc-tests"))]
mod symbolic_response_ipc;
mod system_verilog;
#[cfg(all(test, feature = "ipc-tests"))]
mod temperature_optimization_ipc;
mod templates;
mod tina_import;
mod title_blocks;

use crate::{
    CataloguePage, CatalogueQuery, ComponentLibrary, Edit, Editor, LibrarySnapshot, ModelPreview,
    SchematicEditorOptions, Snapshot, Workspace,
};

type EditorState<'a> = State<'a, Mutex<Workspace>>;
type LibraryState<'a> = State<'a, Mutex<ComponentLibrary>>;
type PreferenceState<'a> = State<'a, Mutex<crate::ResultPreferences>>;
type EditorPreferenceState<'a> = State<'a, Mutex<crate::EditorPreferences>>;
type DrawingPreferenceState<'a> = State<'a, Mutex<crate::DrawingPreferencesState>>;

#[tauri::command]
pub fn analysis_options_dialog(
    state: State<'_, Mutex<crate::AnalysisOptionsState>>,
    workspace: EditorState<'_>,
    action: crate::AnalysisOptionsAction,
) -> Result<crate::AnalysisOptionsReply, String> {
    let mut options = state
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?;
    with_workspace(&workspace, |workspace| {
        let mut reply = options.handle(action, true)?;
        if reply.committed {
            workspace.analysis_workers.preference = options.parallelism();
            workspace.analysis_workers.matrix_compilation = options.matrix_compilation();
            workspace.configure_transient_integration(options.transient_integration()?);
            workspace.configure_analysis_erc(options.erc_options().clone());
            reply.document = Some(workspace.snapshot());
        }
        Ok(reply)
    })
}

#[tauri::command]
async fn select_atmel_studio_folder(
    state: State<'_, Mutex<crate::AnalysisOptionsState>>,
    session: String,
    folder: Option<crate::analysis_options::Folder>,
) -> Result<crate::AnalysisOptionsReply, String> {
    use crate::analysis_options::Folder;
    let request = state
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?
        .prepare_folder(&session, folder.unwrap_or(Folder::Atmel))?;
    let mut picker = rfd::AsyncFileDialog::new().set_title(match request.folder {
        Folder::Atmel => "Select Atmel Studio folder",
        Folder::Arduino => "Select Arduino AVR folder",
        Folder::Library => "Add VHDL library folder",
    });
    if !request.initial.as_os_str().is_empty() {
        picker = picker.set_directory(&request.initial);
    }
    let selected = picker
        .pick_folder()
        .await
        .map(|folder| folder.path().to_path_buf());
    state
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?
        .finish_atmel_folder(request, selected, true)
}

#[tauri::command]
fn help_analysis_options(
    state: State<'_, Mutex<crate::AnalysisOptionsState>>,
    session: String,
) -> Result<(), String> {
    let context = state
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?
        .help_context(&session)?;
    crate::help::show_context(Some(context))
}

#[tauri::command]
fn open_insert_text(
    state: EditorState<'_>,
    owner: String,
    at: tiara_circuit::schematic_document::Point,
) -> Result<crate::TextInsertionInfo, String> {
    with_editor(&state, |editor| editor.open_insert_text(&owner, at)).map(text_entry_capabilities)
}

#[tauri::command]
fn open_edit_text(
    state: EditorState<'_>,
    owner: String,
    id: u32,
) -> Result<crate::TextInsertionInfo, String> {
    with_editor(&state, |editor| editor.open_edit_text(&owner, id)).map(text_entry_capabilities)
}

#[tauri::command]
fn open_schematic_link(
    state: EditorState<'_>,
    owner: String,
    id: u32,
    destination: String,
) -> Result<Option<crate::editor::AnalysisLink>, String> {
    let link = with_editor(&state, |editor| {
        editor.schematic_link(&owner, id, &destination)
    })?;
    match link {
        crate::editor::SchematicLink::Web(url) => schematic_links::open(&url).map(|()| None),
        crate::editor::SchematicLink::Analysis(command) => Ok(Some(command)),
    }
}

const fn text_entry_capabilities(mut info: crate::TextInsertionInfo) -> crate::TextInsertionInfo {
    info.help_available = true;
    info.clipboard_available = true;
    info.file_dialogs_available = true;
    info
}

#[tauri::command]
async fn select_text_save_as(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
    body: String,
) -> Result<Option<String>, String> {
    let request = with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        workspace
            .active_mut()
            .prepare_text_file_save(&session, body)
    })?;
    let selected = pick_equation_destination(request.dialog()).await;
    with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        workspace.stage_text_file_save(&request, selected.as_deref())
    })
}

#[tauri::command]
async fn write_text_equation(
    app: tauri::AppHandle,
    session: String,
    handle: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Workspace>>();
        let exiting = app.state::<ExitPending>();
        with_workspace(&state, |workspace| {
            if exiting.0.load(Ordering::Acquire) {
                return Err("Complete the application close question first.".into());
            }
            workspace.write_text_file_save(&session, &handle, tiara_text::equation_file::write)
        })
    })
    .await
    .map_err(|error| format!("The equation save task failed: {error}"))?
}

#[tauri::command]
async fn open_text_equation(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
) -> Result<Option<String>, String> {
    let request = with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.prepare_text_file_open(&session)
    })?;
    let selected = pick_equation_file(request.dialog()).await;
    with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.validate_text_file_open(&request)
    })?;
    let loaded = tauri::async_runtime::spawn_blocking(move || {
        request.read_with(|_| Ok(selected), tiara_text::equation_file::read)
    })
    .await
    .map_err(|error| format!("The equation file task failed: {error}"))?;
    with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.finish_text_file_open(loaded)
    })
}

async fn pick_equation_file(
    dialog: &crate::editor::EquationFileDialog,
) -> Option<std::path::PathBuf> {
    equation_picker(dialog)
        .pick_file()
        .await
        .map(|file| file.path().to_path_buf())
}

async fn pick_equation_destination(
    dialog: &crate::editor::EquationFileDialog,
) -> Option<std::path::PathBuf> {
    equation_picker(dialog)
        .save_file()
        .await
        .map(|file| file.path().to_path_buf())
        .filter(|path| !path.as_os_str().is_empty())
}

fn equation_picker(dialog: &crate::editor::EquationFileDialog) -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new()
        .add_filter(dialog.filter_name, &[dialog.extension])
        .set_file_name(dialog.file_name)
}

#[tauri::command]
async fn open_equation_document(exiting: State<'_, ExitPending>) -> Result<Option<String>, String> {
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    let Some(path) = pick_equation_file(&crate::editor::EquationFileDialog::default()).await else {
        return Ok(None);
    };
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    let source =
        tauri::async_runtime::spawn_blocking(move || tiara_text::equation_file::read(&path))
            .await
            .map_err(|error| format!("The equation file task failed: {error}"))??;
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    Ok(Some(source))
}

#[tauri::command]
async fn save_equation_document(
    app: tauri::AppHandle,
    exiting: State<'_, ExitPending>,
    source: String,
) -> Result<bool, String> {
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    // Both Save and Save As run the same picker in FUN_01463980.
    let Some(path) = pick_equation_destination(&crate::editor::EquationFileDialog::default()).await
    else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Workspace>>();
        let workspace = state.lock().map_err(|_| "The document lock failed")?;
        if app.state::<ExitPending>().0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        workspace
            .write_equation_document(&path, &source)
            .map(|()| true)
    })
    .await
    .map_err(|error| format!("The equation save task failed: {error}"))?
}

#[tauri::command]
fn help_insert_text(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.show_text_help(&session, true, |context| {
            crate::help::show_context(Some(context))
        })
    })
}

#[tauri::command]
async fn copy_insert_text(
    app: tauri::AppHandle,
    session: String,
    text: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Workspace>>();
        let exiting = app.state::<ExitPending>();
        with_editor(&state, |editor| {
            if exiting.0.load(Ordering::Acquire) {
                return Err("Complete the application close question first.".into());
            }
            editor.copy_text(&session, &text, |selected| {
                app.clipboard()
                    .write_text(selected)
                    .map_err(|error| format!("The clipboard write failed: {error}"))
            })
        })
    })
    .await
    .map_err(|error| format!("The text clipboard task failed: {error}"))?
}

#[tauri::command]
async fn paste_insert_text(
    app: tauri::AppHandle,
    session: String,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Workspace>>();
        let exiting = app.state::<ExitPending>();
        with_editor(&state, |editor| {
            if exiting.0.load(Ordering::Acquire) {
                return Err("Complete the application close question first.".into());
            }
            editor.read_text_for_paste(&session, || {
                if cfg!(windows) && !netlist_clipboard::text_available(&app) {
                    return Ok(None);
                }
                app.clipboard()
                    .read_text()
                    .map(Some)
                    .map_err(|error| format!("The clipboard text could not be read: {error}"))
            })
        })
    })
    .await
    .map_err(|error| format!("The text clipboard task failed: {error}"))?
}

#[tauri::command]
async fn symbol_font_resource() -> Result<crate::symbol_font::SymbolFontResource, String> {
    tauri::async_runtime::spawn_blocking(|| crate::symbol_font::cached().cloned())
        .await
        .map_err(|error| format!("The Symbol font task failed: {error}"))?
}

#[tauri::command]
fn preview_insert_text(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
    body: String,
    format: tiara_text::equation_text::TextFormat,
) -> Result<tiara_text::equation_text::EquationText, String> {
    with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.preview_text(&session, &body, format)
    })
}

#[tauri::command]
fn change_insert_text(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
    action: crate::TextInsertionAction,
) -> Result<Option<Snapshot>, String> {
    with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire)
            && !matches!(action, crate::TextInsertionAction::Cancel)
        {
            return Err("Complete the application close question first.".into());
        }
        workspace.change_insert_text(&session, action)
    })
}

#[tauri::command]
fn open_global_parameters(
    state: EditorState<'_>,
    attached: Option<u32>,
) -> Result<crate::GlobalParameterInfo, String> {
    with_editor(&state, |editor| match attached {
        Some(id) => editor.open_parameter_annotation(id),
        None => Ok(editor.open_global_parameters()),
    })
}

#[tauri::command]
fn change_global_parameters(
    state: EditorState<'_>,
    session: String,
    action: crate::GlobalParameterAction,
) -> Result<crate::GlobalParameterReply, String> {
    with_workspace(&state, |workspace| {
        workspace.change_global_parameters(&session, action)
    })
}

#[tauri::command]
fn open_spice_commands(
    state: EditorState<'_>,
    owner: String,
    at: tiara_circuit::schematic_document::Point,
) -> Result<crate::SpiceCommandInfo, String> {
    with_editor(&state, |editor| editor.open_spice_commands(&owner, at))
}

#[tauri::command]
fn change_spice_commands(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    session: String,
    action: crate::SpiceCommandAction,
) -> Result<Option<Snapshot>, String> {
    with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire) && !matches!(action, crate::SpiceCommandAction::Cancel)
        {
            return Err("Complete the application close question first.".into());
        }
        workspace.change_spice_commands(&session, action)
    })
}

#[tauri::command]
async fn execute_spice_commands(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    preferences: PreferenceState<'_>,
    session: String,
    rows: Vec<tiara_circuit::spice_commands::CommandRow>,
) -> Result<crate::SpiceExecutionReport, String> {
    let width = result_defaults(preferences)?.curve_width;
    let prepared = with_workspace(&state, |workspace| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        workspace.accept_spice_execution(&session, &rows)
    })?;
    let completed = tauri::async_runtime::spawn_blocking(move || prepared.execute(width))
        .await
        .map_err(|error| error.to_string())?;
    with_workspace(&state, |workspace| {
        Ok(workspace.finish_spice_execution(completed))
    })
}

#[tauri::command]
async fn back_annotate(state: EditorState<'_>) -> Result<crate::BackAnnotationReply, String> {
    let prepared = with_editor(&state, |editor| Ok(editor.prepare_back_annotation()))?;
    let chosen = rfd::AsyncFileDialog::new()
        .add_filter(
            crate::editor::BACK_ANNOTATION_FILTER,
            &[crate::editor::BACK_ANNOTATION_EXTENSION],
        )
        .pick_file()
        .await;
    let loaded = if let Some(chosen) = chosen {
        let path = chosen.path().to_path_buf();
        tauri::async_runtime::spawn_blocking(move || crate::PreparedBackAnnotation::read(&path))
            .await
            .map_err(|error| error.to_string())
            .and_then(std::convert::identity)
    } else {
        Ok(None)
    };
    with_workspace(&state, |workspace| {
        workspace.finish_back_annotation(&prepared, loaded)
    })
}

#[tauri::command]
async fn converter_dialog(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    action: crate::ConverterAction,
) -> Result<crate::ConverterReply, String> {
    let task = if matches!(action, crate::ConverterAction::Open) {
        let root = library
            .lock()
            .map_err(|_| "The library lock failed.")?
            .root();
        with_workspace(&state, |workspace| {
            workspace.begin_converters(root, crate::editor::examples_folder())
        })?
    } else {
        with_workspace(&state, |workspace| workspace.converters_action(action))?
    };
    let notice = if task.download_requested {
        crate::websites::Website::ConverterAddOn.open().err()
    } else {
        None
    };
    let mut reply = match task.job {
        crate::ConverterJob::Ready(reply) => *reply,
        crate::ConverterJob::Search(prepared) => {
            let recovery = prepared.clone();
            let completed = tauri::async_runtime::spawn_blocking(move || prepared.execute()).await;
            with_workspace(&state, |workspace| match completed {
                Ok(completed) => workspace.finish_converter_search(completed),
                Err(error) => workspace.fail_converter_search(&recovery, error.to_string()),
            })?
        }
        crate::ConverterJob::Files(prepared) => {
            let reader = prepared.clone();
            let loaded = tauri::async_runtime::spawn_blocking(move || reader.load())
                .await
                .map_err(|error| error.to_string())
                .and_then(std::convert::identity);
            with_workspace(&state, |workspace| {
                workspace.finish_converter_files(&prepared, loaded)
            })?
        }
    };
    reply.notice = notice;
    Ok(reply)
}

#[tauri::command]
async fn ltspice_import(
    state: EditorState<'_>,
    action: crate::LtspiceImportAction,
) -> Result<crate::LtspiceImportReply, String> {
    match action {
        crate::LtspiceImportAction::Open => {
            with_workspace(&state, |workspace| Ok(workspace.open_ltspice_import()))
        }
        crate::LtspiceImportAction::Cancel { session } => with_workspace(&state, |workspace| {
            workspace.cancel_ltspice_import(&session)
        }),
        crate::LtspiceImportAction::Browse { session, file_name } => {
            let prepared = with_workspace(&state, |workspace| {
                workspace.prepare_ltspice_browse(&session, file_name)
            })?;
            let mut picker = rfd::AsyncFileDialog::new();
            if let Some(directory) = &prepared.directory {
                picker = picker.set_directory(directory);
            }
            let selected = picker.pick_file().await;
            with_workspace(&state, |workspace| {
                workspace
                    .finish_ltspice_browse(&prepared, selected.as_ref().map(rfd::FileHandle::path))
            })
        }
        crate::LtspiceImportAction::Import { session, file_name } => {
            let prepared = with_workspace(&state, |workspace| {
                workspace.prepare_ltspice_import(&session, &file_name)
            })?;
            let reader = prepared.clone();
            let loaded = tauri::async_runtime::spawn_blocking(move || reader.read())
                .await
                .map_err(|error| error.to_string())
                .and_then(std::convert::identity);
            with_workspace(&state, |workspace| {
                workspace.finish_ltspice_import(&prepared, loaded)
            })
        }
    }
}

#[tauri::command]
fn steady_state_dialog(
    state: State<'_, Mutex<crate::SteadyStateState>>,
    action: crate::SteadyStateAction,
) -> Result<crate::SteadyStateReply, String> {
    state
        .lock()
        .map_err(|_| "The steady-state settings lock failed.".to_owned())?
        .handle(action)
}

#[tauri::command]
fn interactive_options_dialog(
    state: State<'_, Mutex<crate::InteractiveOptionsState>>,
    action: crate::InteractiveOptionsAction,
) -> Result<crate::InteractiveOptionsReply, String> {
    state
        .lock()
        .map_err(|_| "The Interactive Options lock failed.".to_owned())?
        .handle(action, true)
}

#[tauri::command]
fn help_interactive_options(
    state: State<'_, Mutex<crate::InteractiveOptionsState>>,
    session: String,
) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "The Interactive Options lock failed.".to_owned())?
        .validate_session(&session)?;
    crate::help::show_context(Some(tiara_core::interactive_options::HELP_CONTEXT))
}

#[tauri::command]
fn component_explorer(
    state: EditorState<'_>,
    action: crate::ExplorerAction,
) -> Result<crate::ExplorerReply, String> {
    with_workspace(&state, |workspace| workspace.component_explorer(action))
}

#[tauri::command]
fn pcb_library(state: EditorPreferenceState<'_>) -> Result<String, String> {
    state
        .lock()
        .map(|preferences| preferences.pcb_library().to_owned())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn select_pcb_library(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    command: String,
) -> Result<String, String> {
    with_workspace(&state, |workspace| {
        let library = preferences
            .lock()
            .map_err(|_| "The editor preferences lock failed.".to_owned())?
            .select_pcb_library(&command)?;
        workspace.configure_pcb_library(&library);
        Ok(library)
    })
}

#[tauri::command]
fn open_analysis_parameters(
    state: EditorState<'_>,
) -> Result<crate::AnalysisParametersInfo, String> {
    with_editor(&state, Editor::open_analysis_parameters)
}

#[tauri::command]
async fn analysis_parameter_preset(
    state: EditorState<'_>,
    request: crate::analysis_parameters::presets::Request,
) -> Result<Option<crate::AnalysisParametersInfo>, String> {
    use crate::analysis_parameters::presets::Command;
    let previous = with_workspace(&state, |workspace| request.destination(workspace))?;
    let path = if request.command == Command::Save && previous.is_some() {
        previous
    } else {
        let mut picker = rfd::AsyncFileDialog::new()
            .set_title("Analysis Parameters")
            .add_filter("Analysis parameters", &["prm"])
            .add_filter("Positional text", &["txt"]);
        if let Some(parent) = previous.as_deref().and_then(Path::parent) {
            picker = picker.set_directory(parent);
        }
        let selected = if request.command == Command::Open {
            picker.pick_file().await
        } else {
            let name = previous
                .as_deref()
                .and_then(Path::file_name)
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("Parameters.prm");
            picker.set_file_name(name).save_file().await
        };
        selected.map(|file| file.path().to_path_buf())
    };
    with_workspace(&state, |workspace| request.finish(workspace, path))
}

#[tauri::command]
fn change_analysis_parameters(
    state: EditorState<'_>,
    session: String,
    action: crate::AnalysisParameterAction,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| {
        editor.change_analysis_parameters(&session, action)?;
        Ok(editor.snapshot())
    })
}

#[tauri::command]
fn open_drawing_preferences(
    state: DrawingPreferenceState<'_>,
) -> Result<crate::DrawingPreferencesInfo, String> {
    state
        .lock()
        .map(|mut preferences| preferences.open())
        .map_err(|_| "The drawing preferences lock failed.".into())
}

#[tauri::command]
fn change_drawing_preferences(
    state: DrawingPreferenceState<'_>,
    session: String,
    action: crate::DrawingPreferencesAction,
) -> Result<crate::DrawingPreferencesReply, String> {
    state
        .lock()
        .map_err(|_| "The drawing preferences lock failed.".to_owned())?
        .change(&session, action)
}

#[tauri::command]
fn open_spice_export(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
) -> Result<crate::SpiceExportInfo, String> {
    let extended = preferences
        .lock()
        .map_err(|_| "The editor preferences lock failed.".to_owned())?
        .extended_spice_export();
    with_workspace(&state, |workspace| {
        workspace.open_spice_export_with_targets(extended)
    })
}

#[tauri::command]
fn close_spice_export(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.close_spice_export(&session);
        Ok(())
    })
}

#[derive(Clone, serde::Serialize)]
struct SpiceProgressEvent {
    session: String,
    caption: Option<String>,
}

struct SpiceProgress {
    app: tauri::AppHandle,
    session: String,
}

impl SpiceProgress {
    fn report(&self, caption: Option<&str>) {
        let _ = self.app.emit(
            "tiara:spice-export-progress",
            SpiceProgressEvent {
                session: self.session.clone(),
                caption: caption.map(str::to_owned),
            },
        );
    }
}

impl tiara_simulation::spice_export::ProgressReporter for SpiceProgress {
    fn show(&mut self, caption: &str) {
        self.report(Some(caption));
    }

    fn close(&mut self) {
        self.report(None);
    }
}

#[tauri::command]
async fn export_spice(
    app: tauri::AppHandle,
    state: EditorState<'_>,
    session: String,
    options: crate::SpiceExportOptions,
) -> Result<Option<String>, String> {
    let user_examples =
        tiara_core::editor_settings::settings_path().with_file_name("User Examples");
    let prepared = with_editor(&state, |editor| {
        editor.prepare_spice_export(&session, options, &user_examples)
    })?;
    let file = rfd::AsyncFileDialog::new()
        .add_filter("SPICE circuit", &["cir"])
        .set_file_name(&prepared.suggested_name)
        .set_directory(&prepared.initial_directory)
        .save_file()
        .await;
    let mut progress = SpiceProgress { app, session };
    with_workspace(&state, |workspace| {
        workspace
            .export_spice(
                &prepared,
                file.as_ref().map(rfd::FileHandle::path),
                &mut progress,
            )
            .map(|path| path.map(|path| path.display().to_string()))
    })
}

#[tauri::command]
fn schematic_locked(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|preferences| preferences.schematic_locked())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn exam_manager(
    state: EditorState<'_>,
    owner: String,
    token: Option<String>,
    action: crate::editor::exam_manager::Command,
) -> Result<Snapshot, String> {
    with_workspace(&state, |workspace| {
        workspace.exam_manager(&owner, token.as_deref(), action)
    })
}

#[tauri::command]
fn toggle_schematic_lock(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?
        .toggle_schematic_lock()
}

#[tauri::command]
fn auto_wire(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|preferences| preferences.auto_wire())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn toggle_auto_wire(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|mut preferences| preferences.toggle_auto_wire())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn wire_ids(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|preferences| preferences.wire_ids())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn analysis_switch(
    state: EditorPreferenceState<'_>,
    workspace: EditorState<'_>,
    switch: crate::AnalysisSwitch,
    toggle: bool,
) -> Result<bool, String> {
    if toggle && matches!(switch, crate::AnalysisSwitch::Faults) {
        return with_workspace(&workspace, |workspace| {
            let enabled = state
                .lock()
                .map_err(|_| "The editor preferences lock failed.".to_owned())?
                .toggle_analysis_switch(switch);
            workspace.configure_faults(enabled);
            Ok(enabled)
        });
    }
    let mut preferences = state
        .lock()
        .map_err(|_| "The editor preferences lock failed.".to_owned())?;
    Ok(if toggle {
        preferences.toggle_analysis_switch(switch)
    } else {
        preferences.analysis_switch(switch)
    })
}

#[tauri::command]
fn toggle_wire_ids(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|mut preferences| preferences.toggle_wire_ids())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn editor_language(state: EditorPreferenceState<'_>) -> Result<String, String> {
    state
        .lock()
        .map(|preferences| preferences.language().to_owned())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn ac_base_function(
    state: EditorPreferenceState<'_>,
) -> Result<tiara_core::editor_settings::AcBaseFunction, String> {
    state
        .lock()
        .map(|preferences| preferences.ac_base_function())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn set_ac_base_function(
    state: EditorPreferenceState<'_>,
    value: tiara_core::editor_settings::AcBaseFunction,
) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "The editor preferences lock failed.".to_owned())?
        .set_ac_base_function(value)
}

#[tauri::command]
fn schematic_editor_options(
    state: EditorPreferenceState<'_>,
) -> Result<SchematicEditorOptions, String> {
    state
        .lock()
        .map(|preferences| preferences.schematic_options())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn save_editor_color_schemes(
    state: EditorPreferenceState<'_>,
    definitions: Vec<tiara_core::editor_settings::color_schemes::Scheme>,
) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?
        .save_color_schemes(definitions)
}

#[tauri::command]
fn set_schematic_editor_options(
    state: EditorPreferenceState<'_>,
    workspace: EditorState<'_>,
    autosave: State<'_, autosave::Store>,
    options: SchematicEditorOptions,
) -> Result<(), String> {
    with_workspace(&workspace, |workspace| {
        let mut preferences = state
            .lock()
            .map_err(|_| "The editor preferences lock failed.".to_owned())?;
        preferences.set_schematic_options(options)?;
        autosave.reset(&preferences.schematic_options());
        workspace.configure_tsc_compression(preferences.tsc_compression());
        let headings = preferences.bom_headings();
        drop(preferences);
        workspace.configure_bom_headings(headings);
        Ok(())
    })
}

#[tauri::command]
fn help_editor_options() -> Result<(), String> {
    crate::help::show_context(Some(0x0425))
}

#[tauri::command]
fn select_editor_language(
    state: EditorPreferenceState<'_>,
    command: String,
) -> Result<String, String> {
    state
        .lock()
        .map_err(|_| "The editor preferences lock failed.".to_owned())?
        .select_language(&command)
}

#[tauri::command]
fn page_layout(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|preferences| preferences.page_layout())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn select_schematic_view(state: EditorPreferenceState<'_>, command: String) -> Result<(), String> {
    state
        .lock()
        .map_err(|_| "The editor preferences lock failed.".to_owned())?
        .select_schematic_view(&command)
}

#[tauri::command]
fn select_normal_view(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|mut preferences| preferences.select_normal_view())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn select_page_layout_view(state: EditorPreferenceState<'_>) -> Result<bool, String> {
    state
        .lock()
        .map(|mut preferences| preferences.select_page_layout_view())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn open_print_preview(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
) -> Result<crate::PrintPreviewInfo, String> {
    let page = page_setup(preferences)?;
    with_workspace(&state, |workspace| workspace.open_print_preview(page))
}

#[tauri::command]
fn layout_print_preview(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    session: String,
    measured: Vec<crate::PrintMeasurement>,
) -> Result<crate::PrintLayout, String> {
    let page = page_setup(preferences)?.setup;
    with_editor(&state, |editor| {
        editor.layout_print_preview(&session, &page, &measured)
    })
}

#[tauri::command]
fn validate_print_preview(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    session: String,
    revision: String,
) -> Result<(), String> {
    let page = page_setup(preferences)?.setup;
    with_editor(&state, |editor| {
        editor.validate_print_preview(&session, &revision, &page)
    })
}

#[tauri::command]
fn close_print_preview(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.close_print_preview(&session);
        Ok(())
    })
}

#[tauri::command]
fn page_setup(state: EditorPreferenceState<'_>) -> Result<crate::PageInfo, String> {
    state
        .lock()
        .map(|preferences| preferences.page())
        .map_err(|_| "The editor preferences lock failed.".into())
}

#[tauri::command]
fn change_page_setup(
    state: EditorPreferenceState<'_>,
    change: crate::PageChange,
) -> Result<crate::PageInfo, String> {
    state
        .lock()
        .map_err(|_| "The editor preferences lock failed.".to_owned())?
        .change_page(change)
}

#[derive(Default)]
struct ExitPending(AtomicBool);

#[tauri::command]
fn open_finder(
    state: EditorState<'_>,
    library: LibraryState<'_>,
) -> Result<crate::FinderInfo, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| editor.open_finder(library))
    })
}

#[tauri::command]
fn change_finder_input(
    state: EditorState<'_>,
    session: String,
    query: String,
    position: Option<tiara_core::component_finder::MatchPosition>,
) -> Result<crate::FinderInfo, String> {
    with_editor(&state, |editor| {
        editor.change_finder_input(&session, query, position)
    })
}

#[tauri::command]
fn search_finder(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    session: String,
) -> Result<crate::FinderInfo, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| editor.search_finder(&session, library))
    })
}

#[tauri::command]
fn select_finder(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    session: String,
    revision: String,
    action: crate::FinderSelection,
) -> Result<crate::FinderInfo, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| {
            editor.select_finder(&session, &revision, action, library)
        })
    })
}

#[tauri::command]
fn finder_key(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    session: String,
    revision: String,
    key: char,
    now_ms: i32,
) -> Result<crate::FinderInfo, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| {
            editor.finder_key(&session, &revision, key, now_ms, library)
        })
    })
}

#[tauri::command]
fn insert_finder(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    session: String,
    revision: String,
) -> Result<crate::FinderChoice, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| {
            editor.insert_finder(&session, &revision, library)
        })
    })
}

#[tauri::command]
fn close_finder(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.close_finder(&session);
        Ok(())
    })
}

#[tauri::command]
fn help_finder() -> Result<(), String> {
    crate::help::show_context(Some(0x0468))
}

#[tauri::command]
async fn export_finder(state: EditorState<'_>, session: String) -> Result<Option<String>, String> {
    let prepared = with_editor(&state, |editor| editor.prepare_finder_export(&session))?;
    let file = rfd::AsyncFileDialog::new()
        .add_filter("Text file", &["txt"])
        .set_file_name("components.txt")
        .save_file()
        .await;
    with_workspace(&state, |workspace| {
        workspace
            .export_finder(&prepared, file.as_ref().map(rfd::FileHandle::path))
            .map(|path| path.map(|path| path.display().to_string()))
    })
}

#[tauri::command]
fn open_materials(state: EditorState<'_>) -> Result<crate::MaterialsReport, String> {
    with_workspace(&state, |workspace| Ok(workspace.open_materials()))
}

#[tauri::command]
fn create_materials(
    state: EditorState<'_>,
    session: String,
    settings: tiara_core::bill_of_materials::ReportSettings,
) -> Result<crate::MaterialsReport, String> {
    with_editor(&state, |editor| editor.create_materials(&session, settings))
}

#[tauri::command]
fn close_materials(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.close_materials(&session);
        Ok(())
    })
}

#[tauri::command]
fn validate_materials_print(
    state: EditorState<'_>,
    session: String,
    revision: String,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.validate_materials_output(&session, &revision)
    })
}

#[tauri::command]
fn help_materials() -> Result<(), String> {
    crate::help::show_context(Some(1013))
}

#[tauri::command]
async fn export_materials(
    state: EditorState<'_>,
    session: String,
    revision: String,
) -> Result<Option<String>, String> {
    let prepared = with_editor(&state, |editor| {
        editor.prepare_materials_export(&session, &revision)
    })?;
    let file = rfd::AsyncFileDialog::new()
        .add_filter("Text file", &["txt"])
        .set_file_name(&prepared.suggested_name)
        .save_file()
        .await;
    with_workspace(&state, |workspace| {
        workspace
            .export_materials(&prepared, file.as_ref().map(rfd::FileHandle::path))
            .map(|path| path.map(|path| path.display().to_string()))
    })
}

#[tauri::command]
fn application_info() -> crate::ApplicationInfo {
    crate::application_info()
}

#[tauri::command]
fn open_source_repository() -> Result<(), String> {
    crate::about::open_repository()
}

#[tauri::command]
fn open_website(website: crate::websites::Website) -> Result<(), String> {
    website.open()
}

#[tauri::command]
fn check_electrical_rules(state: EditorState<'_>) -> Result<crate::RulesReport, String> {
    with_editor(&state, |editor| Ok(editor.check_rules()))
}

#[tauri::command]
fn help_rules() -> Result<(), String> {
    crate::help::show_context(Some(1086))
}

#[tauri::command]
fn change_rules_options(
    state: EditorState<'_>,
    options: crate::RulesOptions,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.change_rules_options(options);
        Ok(())
    })
}

#[tauri::command]
fn close_electrical_rules(state: EditorState<'_>) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.close_rules();
        Ok(())
    })
}

#[tauri::command]
fn select_rules_result(
    state: EditorState<'_>,
    session: String,
    index: usize,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| editor.select_rules_result(&session, index))
}

#[tauri::command]
async fn symbolic_dc(state: EditorState<'_>) -> Result<crate::SymbolicReport, String> {
    run_symbolic(state, Editor::prepare_symbolic_dc).await
}

#[tauri::command]
async fn semi_symbolic_dc(state: EditorState<'_>) -> Result<crate::SymbolicReport, String> {
    run_symbolic(state, Editor::prepare_semi_symbolic_dc).await
}

#[tauri::command]
async fn symbolic_transient(state: EditorState<'_>) -> Result<crate::SymbolicReport, String> {
    run_symbolic(state, Editor::prepare_symbolic_transient).await
}

#[tauri::command]
async fn symbolic_transfer(state: EditorState<'_>) -> Result<crate::SymbolicReport, String> {
    run_symbolic(state, Editor::prepare_symbolic_transfer).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TimingSetup {
    end_time: String,
    owner: String,
    repeat_timing: bool,
}

#[tauri::command]
fn open_digital_timing(
    state: EditorState<'_>,
    analysis_options: State<'_, Mutex<crate::AnalysisOptionsState>>,
) -> Result<TimingSetup, String> {
    let legacy = analysis_options
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?
        .old_digital_engine();
    with_editor(&state, |editor| {
        Ok(TimingSetup {
            end_time: editor.open_timing(legacy)?,
            owner: editor.interactive_owner(),
            repeat_timing: legacy,
        })
    })
}

#[tauri::command]
async fn run_digital_timing(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    owner: Option<String>,
    end_time: String,
    ideal: bool,
) -> Result<crate::AnalysisStatus, String> {
    Ok(
        digital_timing(state, library, owner.as_deref(), false, &end_time, ideal)
            .await?
            .analysis,
    )
}

#[derive(serde::Serialize)]
struct HdlDebug {
    analysis: crate::AnalysisStatus,
    trace: Option<tiara_simulation::digital_solver::timing::DebugTrace>,
}

#[tauri::command]
async fn debug_hdl(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    owner: String,
    end_time: String,
    ideal: bool,
) -> Result<HdlDebug, String> {
    digital_timing(state, library, Some(&owner), true, &end_time, ideal).await
}

async fn digital_timing(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    owner: Option<&str>,
    debug: bool,
    end_time: &str,
    ideal: bool,
) -> Result<HdlDebug, String> {
    let prepared = with_library(&library, |library| {
        with_workspace(&state, |workspace| {
            let editor = workspace.active_mut();
            if owner.is_some_and(|owner| owner != editor.interactive_owner()) {
                return Err("The active circuit changed. Reopen Digital Timing Analysis.".into());
            }
            let prepared = editor.prepare_digital_timing(library, end_time, ideal)?;
            workspace.stop_interactive();
            Ok(prepared)
        })
    })?;
    let ((owner, pages), trace) = tauri::async_runtime::spawn_blocking(move || {
        if debug {
            prepared.execute_debug()
        } else {
            prepared.execute().map(|pages| (pages, None))
        }
    })
    .await
    .map_err(|error| error.to_string())??;
    let analysis = with_editor(&state, |editor| editor.finish_result_archive(&owner, pages))?;
    Ok(HdlDebug { analysis, trace })
}

#[tauri::command]
fn digital_steps(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    owner: String,
    changes: tiara_simulation::digital_solver::timing::Waveforms,
    start_ps: Option<u64>,
    ideal: Option<bool>,
) -> Result<crate::DigitalPage, String> {
    with_library(&library, |library| {
        with_workspace(&state, |workspace| {
            let nodes = workspace.active_mut().digital_step_page_with_mode(
                library,
                &owner,
                &changes,
                start_ps.unwrap_or_default(),
                ideal.unwrap_or_default(),
            )?;
            workspace.stop_interactive();
            Ok(nodes)
        })
    })
}

#[tauri::command]
async fn algebraic_transfer(state: EditorState<'_>) -> Result<crate::SymbolicReport, String> {
    run_symbolic(state, Editor::prepare_algebraic_transfer).await
}

#[tauri::command]
async fn dc_optimization(state: EditorState<'_>) -> Result<crate::OptimizationReport, String> {
    let prepared = with_editor(&state, |editor| editor.prepare_dc_optimization())?;
    let completed = tauri::async_runtime::spawn_blocking(move || prepared.execute())
        .await
        .map_err(|error| error.to_string())??;
    with_editor(&state, |editor| editor.finish_dc_optimization(completed))
}

#[tauri::command]
fn open_temperature_optimization(
    state: EditorState<'_>,
) -> Result<crate::TemperatureOptimizationInfo, String> {
    with_editor(&state, Editor::open_temperature_optimization)
}

#[tauri::command]
fn cancel_temperature_optimization(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.cancel_temperature_optimization(&session);
        Ok(())
    })
}

#[tauri::command]
async fn temperature_optimization(
    state: EditorState<'_>,
    session: String,
    draft: crate::TemperatureOptimizationDraft,
) -> Result<crate::OptimizationReport, String> {
    let prepared = with_editor(&state, |editor| {
        editor.prepare_temperature_optimization(&session, &draft)
    })?;
    let result = tauri::async_runtime::spawn_blocking(move || prepared.execute())
        .await
        .map_err(|why| why.to_string())??;
    with_editor(&state, |editor| {
        editor.finish_temperature_optimization(result)
    })
}

#[tauri::command]
fn open_ac_optimization(state: EditorState<'_>) -> Result<crate::AcOptimizationInfo, String> {
    with_editor(&state, Editor::open_ac_optimization)
}

#[tauri::command]
fn cancel_ac_optimization(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.cancel_ac_optimization(&session);
        Ok(())
    })
}

#[tauri::command]
async fn ac_optimization(
    state: EditorState<'_>,
    session: String,
    draft: crate::AcOptimizationDraft,
) -> Result<crate::AcOptimizationReport, String> {
    let prepared = with_editor(&state, |editor| {
        editor.prepare_ac_optimization(&session, &draft)
    })?;
    let completed = tauri::async_runtime::spawn_blocking(move || prepared.execute())
        .await
        .map_err(|error| error.to_string())??;
    with_editor(&state, |editor| editor.finish_ac_optimization(completed))
}

#[tauri::command]
fn current_symbolic_expression(state: EditorState<'_>) -> Result<Option<String>, String> {
    with_editor(&state, |editor| Ok(editor.current_symbolic_expression()))
}

#[tauri::command]
async fn poles_and_zeros(state: EditorState<'_>) -> Result<crate::SymbolicReport, String> {
    run_symbolic(state, Editor::prepare_poles_and_zeros).await
}

async fn run_symbolic(
    state: EditorState<'_>,
    prepare: fn(&Editor) -> Result<crate::PreparedSymbolic, String>,
) -> Result<crate::SymbolicReport, String> {
    let prepared = with_editor(&state, |editor| prepare(editor))?;
    let result = tauri::async_runtime::spawn_blocking(move || prepared.execute())
        .await
        .map_err(|error| error.to_string())??;
    with_editor(&state, |editor| editor.finish_symbolic_transfer(result))
}

#[tauri::command]
fn set_optimization_target(state: EditorState<'_>, id: Option<u32>) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| editor.set_optimization_target(id))
}

#[tauri::command]
fn set_control_object(state: EditorState<'_>, id: Option<u32>) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| editor.set_control_object(id))
}

#[tauri::command]
async fn export_tina_circuit(state: EditorState<'_>) -> Result<Option<String>, String> {
    let prepared = with_editor(&state, Editor::prepare_tina_export)?;
    let file = rfd::AsyncFileDialog::new()
        .add_filter("TINA circuit", &["tsc"])
        .set_file_name(&prepared.suggested_name)
        .save_file()
        .await;
    with_editor(&state, |editor| {
        editor
            .export_tina_circuit(&prepared, file.as_ref().map(rfd::FileHandle::path))
            .map(|path| path.map(|path| path.display().to_string()))
    })
}

#[tauri::command]
async fn export_macro(state: EditorState<'_>) -> Result<Option<String>, String> {
    let prepared = with_editor(&state, |editor| editor.prepare_macro_export())?;
    let file = rfd::AsyncFileDialog::new()
        .add_filter("TIARA Macro", &["tsm"])
        .set_file_name(&prepared.suggested_name)
        .save_file()
        .await;
    with_workspace(&state, |workspace| {
        workspace
            .export_macro(&prepared, file.as_ref().map(rfd::FileHandle::path))
            .map(|path| path.map(|path| path.display().to_string()))
    })
}

#[tauri::command]
fn enter_macro_scope(state: EditorState<'_>) -> Result<Snapshot, String> {
    with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        Ok(())
    })?;
    with_snapshot(&state, Editor::enter_macro_scope)
}

#[tauri::command]
fn leave_macro_scope(state: EditorState<'_>) -> Result<Snapshot, String> {
    with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        Ok(())
    })?;
    with_snapshot(&state, Editor::leave_macro_scope)
}

#[tauri::command]
fn close_application(window: tauri::Window) -> Result<(), String> {
    // A close request reaches the same unsaved-circuit guard as the title bar.
    window.close().map_err(|error| error.to_string())
}

#[tauri::command]
fn component_properties(
    state: EditorState<'_>,
    id: u32,
) -> Result<crate::ComponentProperties, String> {
    with_editor(&state, |editor| editor.component_properties(id))
}

#[tauri::command]
pub fn preview_draft_source(
    state: EditorState<'_>,
    session: String,
    value: String,
    duration: String,
) -> Result<tiara_simulation::generator_preview::GeneratorPreview, String> {
    with_editor(&state, |editor| {
        editor.preview_draft_source(&session, &value, &duration)
    })
}

#[tauri::command]
fn pwl_signal_options(
    text: String,
    scales: Option<[String; 2]>,
) -> Result<tiara_circuit::schematic_file::PwlOptions, String> {
    tiara_circuit::schematic_file::Pwl::options(text, scales)
}

#[tauri::command]
async fn preview_component_signal(
    app: tauri::AppHandle,
    session: String,
    bias: String,
    generator_signal: tiara_circuit::schematic_file::GeneratorSignal,
) -> Result<tiara_simulation::generator_preview::GeneratorPreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        with_editor(&app.state(), |editor| {
            editor.preview_component_signal(&session, &bias, &generator_signal)
        })
    })
    .await
    .map_err(|why| format!("The signal preview task failed: {why}"))?
}

#[tauri::command]
async fn open_psg_file(
    state: EditorState<'_>,
    session: String,
) -> Result<Option<crate::editor::PsgSourceFile>, String> {
    let (_, directory) = with_editor(&state, |editor| editor.psg_file_paths(&session))?;
    let mut dialog = rfd::AsyncFileDialog::new().add_filter("Pulse generator", &["psg"]);
    if let Some(directory) = directory {
        dialog = dialog.set_directory(directory);
    }
    let Some(file) = dialog.pick_file().await else {
        return Ok(None);
    };
    with_editor(&state, |editor| editor.load_psg_file(&session, file.path())).map(Some)
}

#[tauri::command]
async fn save_psg_file(
    state: EditorState<'_>,
    session: String,
    rows: Vec<crate::editor::PulseRow>,
) -> Result<Option<String>, String> {
    let (source, directory, bytes) = with_editor(&state, |editor| {
        let bytes = editor.prepare_psg_file(&session, &rows)?;
        let (source, directory) = editor.psg_file_paths(&session)?;
        Ok((source, directory, bytes))
    })?;
    let name = Editor::psg_save_name(source.as_deref());
    let mut dialog = rfd::AsyncFileDialog::new()
        .add_filter("Pulse generator", &["psg"])
        .set_file_name(name);
    if let Some(directory) = directory {
        dialog = dialog.set_directory(directory);
    }
    let Some(file) = dialog.save_file().await else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| {
        workspace.save_psg_file(&session, file.path(), &bytes)
    })
    .map(Some)
}

#[tauri::command]
async fn open_pwl_signal(
    state: EditorState<'_>,
    session: String,
) -> Result<Option<crate::editor::PwlSourceFile>, String> {
    let (_, directory) = with_editor(&state, |editor| editor.pwl_file_paths(&session))?;
    let mut dialog = rfd::AsyncFileDialog::new().add_filter("PWL waveform", &["pwl"]);
    if let Some(directory) = directory {
        dialog = dialog.set_directory(directory);
    }
    let Some(file) = dialog.pick_file().await else {
        return Ok(None);
    };
    with_editor(&state, |editor| editor.load_pwl_file(&session, file.path())).map(Some)
}

#[tauri::command]
async fn open_wav_signal(
    app: tauri::AppHandle,
    session: String,
    absolute: bool,
) -> Result<Option<crate::editor::WavSourceFile>, String> {
    let directory = with_editor(&app.state(), |editor| {
        editor
            .wav_source_directory(&session)
            .map(|path| path.map(Path::to_path_buf))
    })?;
    let mut dialog = rfd::AsyncFileDialog::new().add_filter("WAV audio", &["wav"]);
    if let Some(directory) = directory {
        dialog = dialog.set_directory(directory);
    }
    let Some(file) = dialog.pick_file().await else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        with_editor(&app.state(), |editor| {
            editor.load_wav_file(&session, &path, absolute)
        })
    })
    .await
    .map_err(|why| format!("The WAV file task failed: {why}"))?
    .map(Some)
}

#[tauri::command]
fn convert_wav_signal_path(
    state: EditorState<'_>,
    session: String,
    path: String,
    absolute: bool,
) -> Result<String, String> {
    with_editor(&state, |editor| {
        editor.convert_wav_path(&session, &path, absolute)
    })
}

#[tauri::command]
async fn read_wav_signal_audio(
    app: tauri::AppHandle,
    session: String,
    path: String,
    absolute: bool,
) -> Result<tauri::ipc::Response, String> {
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        with_editor(&app.state(), |editor| {
            editor.read_wav_audio(&session, &path, absolute)
        })
    })
    .await
    .map_err(|why| format!("The WAV audio task failed: {why}"))??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
async fn save_pwl_signal(
    state: EditorState<'_>,
    session: String,
    text: String,
    save_as: bool,
    repeat_entire: bool,
) -> Result<Option<String>, String> {
    let (source, directory) = with_editor(&state, |editor| editor.pwl_file_paths(&session))?;
    if let Some(path) = source.as_deref().filter(|_| !save_as) {
        return with_editor(&state, |editor| {
            editor.save_pwl_file(&session, path, &text, repeat_entire)
        })
        .map(Some);
    }
    let name = source
        .as_deref()
        .and_then(Path::file_name)
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("signal.pwl");
    let mut dialog = rfd::AsyncFileDialog::new()
        .add_filter("PWL waveform", &["pwl"])
        .set_file_name(name);
    if let Some(directory) = directory {
        dialog = dialog.set_directory(directory);
    }
    let Some(file) = dialog.save_file().await else {
        return Ok(None);
    };
    with_editor(&state, |editor| {
        editor.save_pwl_file(&session, file.path(), &text, repeat_entire)
    })
    .map(Some)
}

#[tauri::command]
#[allow(
    clippy::too_many_arguments,
    reason = "The existing IPC contract has separate optional device fields"
)]
fn apply_component_properties(
    state: EditorState<'_>,
    session: String,
    label: String,
    value: String,
    generator_signal: Option<tiara_circuit::schematic_file::GeneratorSignal>,
    storage_startup: Option<tiara_circuit::schematic_file::StorageStartup>,
    digital_pulse: Option<crate::editor::PulseDraft>,
    switch_high: Option<bool>,
    speaker_io: Option<crate::editor::SpeakerIo>,
    fault: Option<tiara_circuit::schematic_file::ComponentFault>,
    bom_parameters: Option<[String; 4]>,
    module_name: Option<String>,
) -> Result<Snapshot, String> {
    use crate::editor::PropertyEdit;
    with_snapshot(&state, |editor| {
        if fault.is_some()
            && (digital_pulse.is_some() || switch_high.is_some() || speaker_io.is_some())
        {
            return Err(
                "A passive fault cannot be combined with settings for another device.".into(),
            );
        }
        let edit = if let Some(io) = speaker_io {
            if generator_signal.is_some()
                || storage_startup.is_some()
                || digital_pulse.is_some()
                || switch_high.is_some()
            {
                return Err("A speaker cannot apply settings for another device.".into());
            }
            PropertyEdit::Speaker(io)
        } else if let Some(high) = switch_high {
            if generator_signal.is_some() || storage_startup.is_some() || digital_pulse.is_some() {
                return Err("A switch cannot apply generator, storage or pulse fields.".into());
            }
            PropertyEdit::Switch(high)
        } else if let Some(pulse) = &digital_pulse {
            if generator_signal.is_some() || storage_startup.is_some() {
                return Err(
                    "A digital pulse generator cannot apply analog signal or storage settings."
                        .into(),
                );
            }
            PropertyEdit::Pulse(pulse)
        } else {
            PropertyEdit::Analog {
                signal: generator_signal.as_ref(),
                startup: storage_startup.as_ref(),
                fault,
            }
        };
        editor.apply_properties(
            &session,
            label,
            value,
            edit,
            bom_parameters,
            module_name.as_deref(),
        )
    })
}

#[tauri::command]
fn cancel_component_properties(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.cancel_component_properties(&session);
        Ok(())
    })
}

#[tauri::command]
fn result_defaults(state: PreferenceState<'_>) -> Result<crate::ResultDefaults, String> {
    state
        .lock()
        .map(|settings| settings.current())
        .map_err(|_| "The result preferences lock failed".into())
}

#[tauri::command]
fn change_result_defaults(
    state: PreferenceState<'_>,
    change: crate::DefaultChange,
) -> Result<crate::ResultDefaults, String> {
    state
        .lock()
        .map_err(|_| "The result preferences lock failed".to_owned())?
        .change(change)
}

#[tauri::command]
fn result_drawing_pen(
    state: PreferenceState<'_>,
    kind: crate::DrawingKind,
) -> Result<crate::DrawingPen, String> {
    state
        .lock()
        .map(|settings| settings.drawing_pen(kind))
        .map_err(|_| "The result preferences lock failed".into())
}

#[tauri::command]
fn change_result_drawing_pen(
    state: PreferenceState<'_>,
    kind: crate::DrawingKind,
    pen: crate::DrawingPen,
) -> Result<crate::DrawingPen, String> {
    state
        .lock()
        .map_err(|_| "The result preferences lock failed".to_owned())?
        .change_drawing_pen(kind, pen)
}

#[tauri::command]
fn validate_curve_presentation(
    presentation: crate::CurvePresentation,
) -> Result<crate::CurvePresentation, String> {
    presentation.validated()
}

#[tauri::command]
fn validate_axis_presentation(
    presentation: crate::AxisPresentation,
) -> Result<crate::AxisPresentation, String> {
    presentation.validated()
}

#[tauri::command]
async fn choose_axis_font(
    window: tauri::WebviewWindow,
    font: crate::AxisFont,
    theme_color: String,
) -> Result<Option<crate::AxisFont>, String> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let owner = window.clone();
    window
        .run_on_main_thread(move || {
            let result = crate::result_axis::font_picker::select_with(
                &font,
                &theme_color,
                |current, theme| crate::result_axis::font_picker::show(&owner, current, theme),
            );
            let _ = sender.send(result);
        })
        .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || receiver.recv())
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| format!("The font picker did not return a selection: {error}"))?
}

fn loop_gain_choice(preferences: &EditorPreferenceState<'_>) -> Result<Option<bool>, String> {
    preferences
        .lock()
        .map(|prefs| prefs.loop_gain_only())
        .map_err(|_| "The editor preferences lock failed.".into())
}

fn save_loop_gain(preferences: &EditorPreferenceState<'_>, choice: bool) -> Result<(), String> {
    preferences
        .lock()
        .map_err(|_| "The editor preferences lock failed.")?
        .set_loop_gain_only(choice)
}

#[tauri::command]
fn analysis_status(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
) -> Result<crate::AnalysisStatus, String> {
    let choice = loop_gain_choice(&preferences)?;
    with_editor(&state, |editor| {
        let available = editor.load_loop_gain_preference(choice);
        let mut status = editor.analysis_status();
        status.loop_gain_available = Some(available);
        Ok(status)
    })
}

#[cfg(all(test, feature = "ipc-tests"))]
pub struct TableDestination(pub Mutex<Option<PathBuf>>);

async fn nodal_table_destination<R: tauri::Runtime>(window: &tauri::Window<R>) -> Option<PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    if let Some(dest) = window.try_state::<TableDestination>() {
        return dest.0.lock().ok()?.take();
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .set_title("Save visible results")
        .add_filter("Tab-separated text", &["txt", "tsv"])
        .set_file_name("Results.txt")
        .save_file()
        .await
        .map(|file| file.path().to_owned())
}

#[tauri::command]
pub async fn save_nodal_table<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    result_id: String,
    categories: Vec<crate::editor::NodalCategory>,
) -> Result<Option<String>, String> {
    let text = with_editor(&state, |editor| {
        editor.nodal_table_text(&result_id, &categories)
    })?;
    let Some(path) = nodal_table_destination(&window).await else {
        return Ok(None);
    };
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("tsv"))
    {
        return Err("Choose a .txt or .tsv destination.".into());
    }
    tiara_formats::atomic_file::write(&path, text.as_bytes())
        .map_err(|why| format!("Cannot save results. {why}"))?;
    Ok(Some(path.to_string_lossy().into_owned()))
}

#[tauri::command]
fn probe_nodal_voltage(
    state: EditorState<'_>,
    target: crate::NodalProbeTarget,
) -> Result<Option<crate::NodalVoltageReading>, String> {
    with_editor(&state, |editor| editor.probe_nodal_voltage(&target))
}

#[tauri::command]
async fn process_result_curves(
    state: EditorState<'_>,
    request: crate::editor::post_processor::Request,
) -> Result<crate::editor::post_processor::Response, String> {
    let captured = with_editor(&state, |editor| request.capture(editor))?;
    let prepared = tauri::async_runtime::spawn_blocking(move || captured.calculate())
        .await
        .map_err(|why| format!("The Post-processor failed: {why}"))??;
    with_editor(&state, |editor| prepared.apply(editor))
}

#[tauri::command]
pub fn validate_result_print(
    state: EditorState<'_>,
    id: String,
    name: String,
    sample_revision: Option<String>,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.validate_result_page(&id, &name, sample_revision.as_deref())
    })
}

#[tauri::command]
fn change_result_page(
    state: EditorState<'_>,
    action: crate::ResultPageAction,
) -> Result<crate::AnalysisStatus, String> {
    with_editor(&state, |editor| editor.change_result_page(action))
}

#[tauri::command]
async fn open_result_archive(
    state: EditorState<'_>,
) -> Result<Option<crate::AnalysisStatus>, String> {
    let prepared = with_editor(&state, |editor| Ok(editor.prepare_result_archive()))?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Open analysis results")
        .add_filter("Analysis results", &["tdr", "csd", "s2p"])
        .add_filter("TINA diagram archive", &["tdr"])
        .add_filter("Common Simulation Data", &["csd"])
        .add_filter("Two-port Touchstone", &["s2p"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let path = file.path().to_path_buf();
    let (prepared, pages) = tauri::async_runtime::spawn_blocking(move || prepared.read(path))
        .await
        .map_err(|error| error.to_string())??;
    with_editor(&state, |editor| {
        editor.finish_result_archive(&prepared, pages)
    })
    .map(Some)
}

#[tauri::command]
fn stage_result_archive_figure(
    state: EditorState<'_>,
    page_id: String,
    plot: usize,
    revision: u32,
    action: crate::ArchiveFigureAction,
) -> Result<crate::AnalysisStatus, String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_figure(&page_id, plot, revision, &action)
    })
}

#[tauri::command]
fn stage_result_archive_layout(
    state: EditorState<'_>,
    page_id: String,
    layouts: Vec<crate::ArchiveLayout>,
) -> Result<crate::AnalysisStatus, String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_layout(&page_id, layouts)
    })
}

#[tauri::command]
fn stage_result_archive_grid(
    state: EditorState<'_>,
    page_id: String,
    plot: usize,
    slot: usize,
) -> Result<crate::AnalysisStatus, String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_grid(&page_id, plot, slot)
    })
}

#[tauri::command]
fn stage_result_archive_axis(
    state: EditorState<'_>,
    page_id: String,
    plot: usize,
    axis: crate::ArchiveAxis,
    previous: crate::AxisPresentation,
    presentation: crate::AxisPresentation,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_axis(&page_id, plot, axis, &previous, presentation)
    })
}

#[tauri::command]
fn stage_result_archive_text(
    state: EditorState<'_>,
    page_id: String,
    plot: usize,
    action: crate::ArchiveTextAction,
) -> Result<u32, String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_text(&page_id, plot, &action)
    })
}

#[tauri::command]
fn stage_result_archive_visibility(
    state: EditorState<'_>,
    page_id: String,
    plot: usize,
    curve: usize,
    visible: bool,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_visibility(&page_id, plot, curve, visible)
    })
}

#[tauri::command]
fn stage_result_archive_view(
    state: EditorState<'_>,
    page_id: String,
    view: crate::ArchiveView,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_view(&page_id, view)
    })
}

#[tauri::command]
fn stage_result_archive_pens(
    state: EditorState<'_>,
    page_id: String,
    plot: usize,
    curves: Vec<usize>,
    previous: crate::CurvePresentation,
    presentation: crate::CurvePresentation,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.stage_result_archive_pens(&page_id, plot, &curves, &previous, presentation)
    })
}

#[tauri::command]
async fn save_result_archive(
    state: EditorState<'_>,
    page_id: String,
    save_as: bool,
    plots: Option<Vec<crate::ComputedArchivePlot>>,
    sample_revision: Option<String>,
) -> Result<Option<crate::AnalysisStatus>, String> {
    if let Some(plots) = plots {
        let prepared = with_editor(&state, |editor| {
            editor.prepare_computed_archive_save(&page_id, sample_revision.as_deref(), plots)
        })?;
        let Some(destination) = result_archive_destination(prepared.path(), save_as).await else {
            return Ok(None);
        };
        let encoded = tauri::async_runtime::spawn_blocking(move || prepared.encode())
            .await
            .map_err(|error| error.to_string())??;
        return with_workspace(&state, |workspace| {
            workspace.finish_computed_archive_save(encoded, &destination)
        })
        .map(Some);
    }
    let prepared = with_editor(&state, |editor| {
        editor.prepare_result_archive_save(&page_id)
    })?;
    let Some(destination) = result_archive_destination(prepared.path(), save_as).await else {
        return Ok(None);
    };
    with_workspace(&state, |workspace| {
        workspace.finish_result_archive_save(&prepared, &destination)
    })
    .map(Some)
}

async fn result_archive_destination(previous: Option<&Path>, save_as: bool) -> Option<PathBuf> {
    if let Some(path) = previous.filter(|_| !save_as) {
        return Some(path.into());
    }
    let name = previous.and_then(Path::file_name).map_or_else(
        || "Analysis Results.tdr".into(),
        std::ffi::OsStr::to_string_lossy,
    );
    let mut picker = rfd::AsyncFileDialog::new()
        .set_title("Save diagram archive as")
        .add_filter("TINA diagram archive", &["tdr"])
        .set_file_name(name.as_ref());
    if let Some(directory) = previous.and_then(Path::parent) {
        picker = picker.set_directory(directory);
    }
    picker
        .save_file()
        .await
        .map(|file| file.path().to_path_buf())
}

#[tauri::command]
pub fn cancel_analysis_run(state: EditorState<'_>, run_id: String) -> Result<bool, String> {
    with_workspace(&state, |workspace| {
        Ok(workspace.analysis_workers.cancel(&run_id))
    })
}

#[tauri::command]
pub async fn analysis_run(
    state: EditorState<'_>,
    preferences: PreferenceState<'_>,
    editor_preferences: EditorPreferenceState<'_>,
    library: LibraryState<'_>,
    request: crate::AnalysisRequest,
    run_id: Option<String>,
) -> Result<crate::AnalysisRun, String> {
    let width = result_defaults(preferences)?.curve_width;
    if matches!(request, crate::AnalysisRequest::Repeat) {
        let repeat = with_library(&library, |library| {
            with_workspace(&state, |workspace| {
                workspace.prepare_interactive_repeat(library, width)
            })
        })?;
        if let Some(repeat) = repeat {
            let status = interactive::complete(&state, Some(repeat)).await?;
            if let Some(reason) = status.notice {
                return Err(reason);
            }
            return status
                .analysis
                .result
                .ok_or_else(|| "The Digital repeat returned no result".into());
        }
    }
    let basis = ac_base_function(editor_preferences.clone())?;
    let (prepared, control) = with_workspace(&state, |workspace| {
        let control = workspace.analysis_workers.begin(run_id)?;
        workspace.stop_interactive();
        workspace
            .active_mut()
            .prepare_analysis_saving(request, |value| save_loop_gain(&editor_preferences, value))
            .map(|prepared| (prepared.with_ac_base_function(basis), control))
    })?;
    execute_analysis(&state, prepared, width, control)
        .await?
        .ok_or_else(|| "The analysis returned no result page.".into())
}

#[tauri::command]
async fn analysis_result_wav(
    state: EditorState<'_>,
    page_id: String,
    sample_revision: Option<String>,
    plot_index: Option<usize>,
    selected_columns: Option<Vec<usize>>,
) -> Result<tauri::ipc::Response, String> {
    let prepared = with_editor(&state, |editor| {
        editor.prepare_result_audio(
            &page_id,
            sample_revision.as_deref(),
            plot_index.unwrap_or_default(),
            selected_columns.as_deref(),
        )
    })?;
    let (prepared, bytes) = tauri::async_runtime::spawn_blocking(move || {
        let bytes = prepared.encode()?;
        Ok::<_, String>((prepared, bytes))
    })
    .await
    .map_err(|why| format!("The result audio task failed: {why}"))??;
    with_editor(&state, |editor| editor.validate_result_audio(&prepared))?;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
async fn export_result_wav(
    state: EditorState<'_>,
    page_id: String,
    sample_revision: Option<String>,
    plot_index: Option<usize>,
    selected_columns: Option<Vec<usize>>,
) -> Result<Option<String>, String> {
    let source = with_editor(&state, |editor| {
        editor.result_audio_source(&page_id, sample_revision.as_deref())
    })?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Save diagram to WAV")
        .add_filter("WAV files", &["wav"])
        .set_file_name("tcurve.wav")
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let destination = file.path().to_path_buf();
    let (prepared, bytes) = tauri::async_runtime::spawn_blocking(move || {
        let prepared =
            source.prepare(plot_index.unwrap_or_default(), selected_columns.as_deref())?;
        let bytes = prepared.encode()?;
        Ok::<_, String>((prepared, bytes))
    })
    .await
    .map_err(|why| format!("The result audio task failed: {why}"))??;
    with_workspace(&state, |workspace| {
        workspace.finish_result_audio_export(&prepared, &bytes, &destination)
    })?;
    Ok(Some(destination.to_string_lossy().into_owned()))
}

async fn execute_analysis(
    state: &EditorState<'_>,
    prepared: crate::PreparedAnalysis,
    width: u8,
    control: std::sync::Arc<crate::editor::analysis_workers::Run>,
) -> Result<Option<crate::AnalysisRun>, String> {
    let (prepared, pages) = solve_analysis(prepared, width, control.clone()).await?;
    // Publication and cancellation take the same workspace lock. Drop the
    // final run handle before releasing it so a late stop cannot succeed.
    with_editor(state, move |editor| {
        control.check()?;
        drop(control);
        editor.finish_analysis_pages(&prepared, pages)
    })
}

async fn solve_analysis(
    prepared: crate::PreparedAnalysis,
    width: u8,
    control: std::sync::Arc<crate::editor::analysis_workers::Run>,
) -> Result<(crate::PreparedAnalysis, Vec<crate::AnalysisRun>), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (mut pages, matrix) =
            control.execute(prepared.is_sweep(), || prepared.execute_pages())?;
        for page in &mut pages {
            page.curve_width = width;
            let route = crate::editor::analysis_workers::matrix_route(
                &matrix,
                page.engine == "External simulator",
            );
            page.summary.push_str(" · ");
            page.summary.push_str(route);
        }
        Ok((prepared, pages))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn open_noise_analysis(state: EditorState<'_>) -> Result<crate::NoiseDialog, String> {
    with_editor(&state, Editor::open_noise_analysis)
}

#[tauri::command]
fn accept_noise_analysis(
    state: EditorState<'_>,
    session: String,
    settings: tiara_simulation::noise::NoiseSettings,
) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.accept_noise_analysis(&session, settings)
    })
}

#[tauri::command]
fn cancel_noise_analysis(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.cancel_noise_analysis(&session);
        Ok(())
    })
}

#[tauri::command]
fn help_noise_analysis() -> Result<(), String> {
    crate::help::show_context(Some(0x45f))
}

#[tauri::command]
async fn run_noise_analysis(
    state: EditorState<'_>,
    preferences: PreferenceState<'_>,
    session: Option<String>,
) -> Result<crate::AnalysisStatus, String> {
    let width = result_defaults(preferences)?.curve_width;
    let (prepared, control) = with_workspace(&state, |workspace| {
        let control = workspace.analysis_workers.begin(None)?;
        let editor = workspace.active_mut();
        let request = match session.as_deref() {
            Some(id) => editor.take_noise_analysis(id)?,
            None if editor.can_repeat_noise() => crate::AnalysisRequest::Repeat,
            None => return Err("No previous Noise Analysis is available.".into()),
        };
        workspace.stop_interactive();
        Ok((workspace.active_mut().prepare_analysis(request)?, control))
    })?;
    let (prepared, pages) = solve_analysis(prepared, width, control).await?;
    with_editor(&state, |editor| {
        editor.finish_analysis_pages(&prepared, pages)?;
        Ok(editor.analysis_status())
    })
}

#[tauri::command]
fn open_batch_simulation(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
) -> Result<crate::BatchDialog, String> {
    let choice = loop_gain_choice(&preferences)?;
    with_editor(&state, |editor| {
        editor.load_loop_gain_preference(choice);
        editor.open_batch_simulation()
    })
}

#[tauri::command]
fn accept_batch_simulation(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    session: String,
    settings: crate::BatchSettings,
) -> Result<Vec<crate::BatchIssue>, String> {
    with_editor(&state, |editor| {
        editor.accept_batch_simulation_saving(&session, settings, |value| {
            save_loop_gain(&preferences, value)
        })
    })
}

#[tauri::command]
fn cancel_batch_simulation(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.cancel_batch_simulation(&session);
        Ok(())
    })
}

#[tauri::command]
fn help_batch_simulation() -> Result<(), String> {
    crate::help::show_context(Some(0x4b1))
}

#[tauri::command]
async fn run_batch_simulation(
    state: EditorState<'_>,
    preferences: PreferenceState<'_>,
    session: String,
) -> Result<crate::BatchReport, String> {
    let width = result_defaults(preferences)?.curve_width;
    let (mut batch, control) = with_workspace(&state, |workspace| {
        let control = workspace.analysis_workers.begin(None)?;
        let batch = workspace.active_mut().take_batch_simulation(&session)?;
        if !batch.requests.is_empty() {
            workspace.stop_interactive();
        }
        Ok((batch, control))
    })?;
    let mut issues = Vec::new();
    for (analysis, request) in std::mem::take(&mut batch.requests) {
        let prepared = with_editor(&state, |editor| {
            batch.validate_source(editor)?;
            Ok(editor.prepare_batch_analysis(request))
        })?;
        let result = match prepared {
            Ok(prepared) => execute_analysis(&state, prepared, width, control.clone()).await,
            Err(error) => Err(error),
        };
        if let Err(message) = result {
            issues.push(crate::BatchIssue { analysis, message });
        }
    }
    let status = with_editor(&state, |editor| {
        batch.validate_source(editor)?;
        Ok(editor.analysis_status())
    })?;
    Ok(crate::BatchReport { status, issues })
}

#[tauri::command]
fn open_fourier_series(
    state: EditorState<'_>,
    source: Option<crate::SeriesSource>,
) -> Result<crate::SeriesDialog, String> {
    with_editor(&state, |editor| editor.open_series(source))
}

#[tauri::command]
async fn calculate_fourier_series(
    app: tauri::AppHandle,
    state: EditorState<'_>,
    session: String,
    settings: crate::SeriesSettings,
) -> Result<crate::SeriesCalculation, String> {
    let prepared = with_editor(&state, |editor| editor.prepare_series(&session, settings))?;
    let completed = tauri::async_runtime::spawn_blocking(move || prepared.execute())
        .await
        .map_err(|error| error.to_string())??;
    with_editor(&state, |editor| {
        editor.accept_series(completed, |text| {
            app.clipboard()
                .write_text(text)
                .map_err(|error| format!("The coefficient table could not be copied: {error}"))
        })
    })
}

#[tauri::command]
fn draw_fourier_series(
    state: EditorState<'_>,
    preferences: PreferenceState<'_>,
    session: String,
    calculation: String,
) -> Result<crate::AnalysisStatus, String> {
    let width = result_defaults(preferences)?.curve_width;
    with_editor(&state, |editor| {
        editor.draw_series(&session, &calculation, width)?;
        Ok(editor.analysis_status())
    })
}

#[tauri::command]
fn cancel_fourier_series(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.cancel_series(&session);
        Ok(())
    })
}

#[tauri::command]
fn open_fourier_spectrum(
    state: EditorState<'_>,
    source: Option<crate::SeriesSource>,
) -> Result<crate::SpectrumDialog, String> {
    with_editor(&state, |editor| editor.open_spectrum(source))
}

#[tauri::command]
async fn run_fourier_spectrum(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    preferences: PreferenceState<'_>,
    analysis_options: State<'_, Mutex<crate::AnalysisOptionsState>>,
    session: String,
    settings: crate::SpectrumSettings,
) -> Result<crate::AnalysisStatus, String> {
    let width = result_defaults(preferences)?.curve_width;
    let precision = analysis_options
        .lock()
        .map_err(|_| "The Analysis Options lock failed.")?
        .numeric_precision();
    let prepared = with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.prepare_spectrum(&session, settings, precision)
    })?;
    let completed = tauri::async_runtime::spawn_blocking(move || prepared.execute())
        .await
        .map_err(|error| error.to_string())??;
    with_editor(&state, |editor| {
        if exiting.0.load(Ordering::Acquire) {
            return Err("Complete the application close question first.".into());
        }
        editor.finish_spectrum(completed, width)
    })
}

#[tauri::command]
fn cancel_fourier_spectrum(state: EditorState<'_>, session: String) -> Result<(), String> {
    with_editor(&state, |editor| {
        editor.cancel_spectrum(&session);
        Ok(())
    })
}

#[tauri::command]
fn help_contents() -> Result<(), String> {
    crate::help::show_context(None)
}

#[tauri::command]
fn help_digital_timing() -> Result<(), String> {
    crate::help::show_context(Some(tiara_core::digital_timing_dialog::HELP_CONTEXT))
}

#[tauri::command]
fn help_phasor_vector() -> Result<(), String> {
    // CSArrowDlg.FormCreate (01ac9400) selects the Vector Properties topic.
    crate::help::show_context(Some(0x0217))
}

#[tauri::command]
fn help_result_drawing_pen() -> Result<(), String> {
    crate::help::show_context(Some(0x020c))
}

#[tauri::command]
fn help_picture_properties() -> Result<(), String> {
    // WMFPropsDlg.FormCreate (010b65f0) sets the Picture Properties help context.
    crate::help::show_context(Some(1000))
}

#[tauri::command]
async fn schematic_picture_preview(
    state: EditorState<'_>,
    owner: String,
    id: u32,
    pending: Option<bool>,
    selection: Option<u32>,
) -> Result<tauri::ipc::Response, String> {
    let image = if let Some(token) = selection {
        with_workspace(&state, |workspace| {
            workspace.selection_picture(&owner, token, id)
        })?
    } else {
        with_editor(&state, |editor| {
            if pending == Some(true) {
                editor.prepare_staged_picture_preview(&owner, id)
            } else {
                editor.prepare_picture_preview(&owner, id)
            }
        })?
    };
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        crate::editor::schematic_picture_preview(&image)
    })
    .await
    .map_err(|error| format!("The picture preview task failed: {error}"))??;
    Ok(tauri::ipc::Response::new(bytes))
}

#[tauri::command]
fn schematic_picture_properties(
    state: EditorState<'_>,
    owner: String,
    id: u32,
) -> Result<crate::editor::PicturePropertyInfo, String> {
    with_editor(&state, |editor| editor.picture_properties(&owner, id))
}

#[tauri::command]
fn apply_schematic_picture_properties(
    state: EditorState<'_>,
    owner: String,
    id: u32,
    original: tiara_circuit::schematic_file::PictureProperties,
    properties: tiara_circuit::schematic_file::PictureProperties,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| {
        editor.apply_picture_properties(&owner, id, &original, &properties)
    })
}

#[tauri::command]
fn place_schematic_picture(
    state: EditorState<'_>,
    owner: String,
    id: u32,
    at: tiara_circuit::schematic_document::Point,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| {
        editor.place_clipboard_picture(&owner, id, at)
    })
}

#[tauri::command]
fn discard_schematic_picture(state: EditorState<'_>, owner: String, id: u32) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.discard_clipboard_picture(&owner, id);
        Ok(())
    })
}

#[tauri::command]
fn place_schematic_selection(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    owner: String,
    id: u32,
    at: tiara_circuit::schematic_document::Point,
    rename_duplicate_wire_ids: Option<bool>,
) -> Result<Snapshot, String> {
    let labels = schematic_editor_options(preferences)?.paste_labels();
    with_workspace(&state, |workspace| {
        workspace.place_clipboard_selection(&owner, id, at, labels, rename_duplicate_wire_ids)
    })
}

#[tauri::command]
fn discard_schematic_selection(
    state: EditorState<'_>,
    owner: String,
    id: u32,
) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.discard_clipboard_selection(&owner, id);
        Ok(())
    })
}

#[tauri::command]
async fn copy_result_image(
    window: tauri::WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(frame) = request.body() else {
        return Err("The diagram image request requires raw pixel data.".into());
    };
    let frame = frame.clone();
    #[cfg(windows)]
    let task = {
        let owner = window.hwnd().map_err(|error| error.to_string())?.0 as usize;
        tauri::async_runtime::spawn_blocking(move || {
            crate::result_image::ResultImage::publish(&frame, |image| image.copy_windows(owner))
        })
    };
    #[cfg(not(windows))]
    let task = {
        let app = window.app_handle().clone();
        tauri::async_runtime::spawn_blocking(move || {
            crate::result_image::ResultImage::publish(&frame, |image| {
                let bitmap = tauri::image::Image::new(image.rgba, image.width, image.height);
                app.clipboard().write_image(&bitmap).map_err(|error| {
                    format!("The diagram could not be copied to the clipboard: {error}")
                })
            })
        })
    };
    task.await
        .map_err(|error| format!("The diagram clipboard task failed: {error}"))??;
    #[cfg(windows)]
    let _ = window.emit("tiara:schematic-clipboard", ());
    Ok(())
}

#[tauri::command]
fn prepare_result_text(
    draft: crate::ResultTextDraft,
) -> Result<tiara_text::equation_text::EquationText, String> {
    draft.prepare()
}

#[tauri::command]
fn help_equation_editor() -> Result<(), String> {
    crate::help::show_context(Some(0x0210))
}

#[tauri::command]
fn help_result_text() -> Result<(), String> {
    crate::help::show_context(Some(0x020b))
}

#[tauri::command]
fn model_preview(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    id: usize,
) -> Result<ModelPreview, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| editor.preview_model(library.model(id)?))
    })
}

#[tauri::command]
fn place_model(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    id: usize,
    at: tiara_circuit::schematic_document::Point,
) -> Result<Snapshot, String> {
    with_library(&library, |library| {
        with_snapshot(&state, |editor| editor.place_model(library.model(id)?, at))
    })
}

#[tauri::command]
fn library_snapshot(state: LibraryState<'_>) -> Result<LibrarySnapshot, String> {
    with_library(&state, |library| Ok(library.snapshot()))
}

#[tauri::command]
async fn reload_library(
    app: tauri::AppHandle,
    // Both handlers select library operation 3. FUN_01c9c310 passes flag 0
    // (Recompile), FUN_01c9c2c0 passes flag 1 (Rebuild). Import omits both.
    mode: Option<crate::library::spice_index::Mode>,
) -> Result<crate::LibraryReload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<ComponentLibrary>>();
        let mut library = state
            .lock()
            .map_err(|_| "The component library lock failed.")?;
        let pending = library
            .prepare_reload(mode)
            .map_err(|error| error.to_string())?;
        // Keep the catalogue stable until the workspace and library have
        // both accepted the new index.
        let result = with_workspace(&app.state(), |workspace| {
            pending
                .publish(workspace, &mut library)
                .map_err(|error| error.to_string())
        });
        drop(library);
        result
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn reread_symbol_database(
    state: EditorState<'_>,
    library: LibraryState<'_>,
) -> Result<Snapshot, String> {
    // FUN_01c8f290 rebuilds the symbol collection and redraws the schematic.
    with_library(&library, |library| {
        with_workspace(&state, |workspace| {
            Ok(workspace.reread_symbol_database(library))
        })
    })
}

#[tauri::command]
fn component_preview(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    id: String,
) -> Result<ModelPreview, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| {
            editor.preview_component(&library.component(&id)?)
        })
    })
}

#[tauri::command]
fn place_component(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    id: String,
    at: tiara_circuit::schematic_document::Point,
) -> Result<Snapshot, String> {
    with_library(&library, |library| {
        with_snapshot(&state, |editor| {
            editor.place_component(&library.component(&id)?, at)
        })
    })
}

#[tauri::command]
fn catalogue_search(
    state: LibraryState<'_>,
    query: CatalogueQuery,
) -> Result<CataloguePage, String> {
    with_library(&state, |library| library.search(&query))
}

fn with_library<T>(
    state: &LibraryState<'_>,
    action: impl FnOnce(&ComponentLibrary) -> Result<T, String>,
) -> Result<T, String> {
    let library = state
        .lock()
        .map_err(|_| "The component library lock failed.")?;
    action(&library)
}

fn with_editor<T>(
    state: &EditorState<'_>,
    action: impl FnOnce(&mut Editor) -> Result<T, String>,
) -> Result<T, String> {
    let mut workspace = state
        .lock()
        .map_err(|_| "The document lock failed".to_string())?;
    workspace.reconcile_interactive();
    let result = action(workspace.active_mut());
    workspace.reconcile_interactive();
    result
}

fn with_workspace<T>(
    state: &EditorState<'_>,
    action: impl FnOnce(&mut Workspace) -> Result<T, String>,
) -> Result<T, String> {
    let mut workspace = state
        .lock()
        .map_err(|_| "The document lock failed".to_string())?;
    workspace.reconcile_interactive();
    let result = action(&mut workspace);
    workspace.reconcile_interactive();
    result
}

fn with_snapshot(
    state: &EditorState<'_>,
    action: impl FnOnce(&mut Editor) -> Result<Snapshot, String>,
) -> Result<Snapshot, String> {
    with_workspace(state, |workspace| {
        let snapshot = action(workspace.active_mut())?;
        Ok(workspace.decorate(snapshot))
    })
}

#[tauri::command]
fn snapshot(state: EditorState<'_>) -> Result<Snapshot, String> {
    with_workspace(&state, |workspace| Ok(workspace.initial_snapshot()))
}

#[tauri::command]
async fn edit(
    window: tauri::WebviewWindow,
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    edit: Edit,
) -> Result<Snapshot, String> {
    if matches!(&edit, Edit::Paste {}) {
        #[cfg(windows)]
        return paste_schematic(
            &state,
            schematic_editor_options(preferences)?.save_picture_as_gif,
        )
        .await;
        #[cfg(not(windows))]
        return with_workspace(
            &state,
            |workspace| Ok(workspace.stage_clipboard_selection()),
        );
    }
    #[cfg(windows)]
    if matches!(&edit, Edit::Copy {} | Edit::Cut {}) {
        return copy_schematic(&window, SchematicCopy::Edit(edit)).await;
    }
    #[cfg(not(windows))]
    let _ = window;
    let automatic = edit.routes_wires() && auto_wire(preferences)?;
    with_workspace(&state, |workspace| {
        workspace.edit_schematic(edit, automatic)
    })
}

#[cfg(windows)]
enum SchematicCopy {
    Edit(Edit),
    Artwork(Vec<u8>),
}

#[tauri::command]
async fn copy_schematic_artwork(
    window: tauri::WebviewWindow,
    request: tauri::ipc::Request<'_>,
) -> Result<Snapshot, String> {
    #[cfg(windows)]
    {
        let tauri::ipc::InvokeBody::Raw(frame) = request.body() else {
            return Err("The schematic image request requires raw pixel data.".into());
        };
        copy_schematic(&window, SchematicCopy::Artwork(frame.clone())).await
    }
    #[cfg(not(windows))]
    {
        let _ = (window, request);
        Err("Schematic clipboard image publishing is available on Windows.".into())
    }
}

#[cfg(windows)]
async fn copy_schematic(
    window: &tauri::WebviewWindow,
    request: SchematicCopy,
) -> Result<Snapshot, String> {
    use crate::result_image::{SchematicArtwork, write_schematic_clipboard};

    let owner = window.hwnd().map(|handle| handle.0 as usize);
    let app = window.app_handle().clone();
    let snapshot = tauri::async_runtime::spawn_blocking(move || {
        let (edit, artwork) = match request {
            SchematicCopy::Edit(edit) => (edit, None),
            SchematicCopy::Artwork(ref frame) => {
                let artwork = SchematicArtwork::decode(frame)?;
                let edit = if artwork.cut { Edit::Cut {} } else { Edit::Copy {} };
                (edit, Some(artwork))
            }
        };
        let source = artwork.as_ref().map(|artwork| artwork.source.as_str());
        let image = artwork.as_ref().map(|artwork| &artwork.image);
        with_workspace(&app.state::<Mutex<Workspace>>(), |workspace| {
            workspace.edit_schematic_and_publish(edit, source, |bytes| {
                let owner = owner.map_err(|error| error.to_string())?;
                let (selection, notice) = match bytes {
                    Ok(bytes) => (Some(bytes), None),
                    Err(error) if image.is_some() => (None, Some(format!(
                        "The editable selection is available in TIARA. Windows clipboard export used an image. {error}"
                    ))),
                    Err(error) => return Err(error),
                };
                let (sequence, mut notices) = write_schematic_clipboard(owner, selection.as_deref(), image)?;
                notices.extend(notice);
                Ok((sequence, notices))
            })
        })
    })
    .await
    .map_err(|error| format!("The schematic clipboard task failed: {error}"))??;
    let _ = window.emit("tiara:schematic-clipboard", ());
    Ok(snapshot)
}

#[cfg(windows)]
async fn paste_schematic(state: &EditorState<'_>, gif: bool) -> Result<Snapshot, String> {
    use crate::result_image::{SchematicClipboardContents, read_schematic_clipboard};

    let (owner, revision, excluded) =
        with_workspace(state, |workspace| Ok(workspace.clipboard_context()))?;
    let contents =
        tauri::async_runtime::spawn_blocking(move || read_schematic_clipboard(excluded, gif))
            .await
            .map_err(|error| format!("The schematic clipboard task failed: {error}"))??;
    with_workspace(state, |workspace| {
        let (current_owner, current_revision, _) = workspace.clipboard_context();
        if current_owner != owner {
            return Err("The active schematic changed while reading the clipboard.".into());
        }
        if current_revision != revision {
            return Err("The clipboard selection changed. Paste again.".into());
        }
        match contents {
            Some(SchematicClipboardContents::Selection(bytes)) => {
                workspace.stage_external_clipboard_selection(&bytes)
            }
            Some(SchematicClipboardContents::Picture(picture)) => {
                let snapshot = workspace.active_mut().stage_picture(picture);
                Ok(workspace.decorate(snapshot))
            }
            None => Ok(workspace.stage_clipboard_selection()),
        }
    })
}

#[tauri::command]
fn last_component(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    owner: String,
) -> Result<crate::LastComponentChoice, String> {
    with_library(&library, |library| {
        with_editor(&state, |editor| editor.last_component(&owner, library))
    })
}

#[tauri::command]
fn activate_document(state: EditorState<'_>, id: String) -> Result<Snapshot, String> {
    with_workspace(&state, |workspace| workspace.activate(&id))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
enum NewDocumentKind {
    Native,
    Macro,
    Example,
}

#[tauri::command]
fn new_document(
    state: EditorState<'_>,
    library: LibraryState<'_>,
    kind: NewDocumentKind,
) -> Result<Snapshot, String> {
    match kind {
        NewDocumentKind::Native => {
            let installation = with_library(&library, |library| Ok(library.root()))?;
            with_workspace(&state, |workspace| {
                workspace.new_native_document(installation)
            })
        }
        NewDocumentKind::Macro => {
            with_workspace(&state, |workspace| Ok(workspace.new_document(false)))
        }
        NewDocumentKind::Example => {
            with_workspace(&state, |workspace| Ok(workspace.new_document(true)))
        }
    }
}

#[tauri::command]
async fn open_document(state: EditorState<'_>) -> Result<Snapshot, String> {
    open_from_picker(state, None).await
}

#[tauri::command]
async fn open_examples(state: EditorState<'_>) -> Result<Snapshot, String> {
    open_from_picker(state, crate::editor::examples_folder()).await
}

async fn open_from_picker(
    state: EditorState<'_>,
    folder: Option<std::path::PathBuf>,
) -> Result<Snapshot, String> {
    with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        Ok(())
    })?;
    let mut dialog =
        rfd::AsyncFileDialog::new().add_filter("TIARA macro or TINA circuit", &["tsm", "tsc"]);
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    let file = dialog.pick_file().await;
    with_workspace(&state, |workspace| match &file {
        Some(file) => workspace.open(file.path()),
        None => Ok(workspace.snapshot()),
    })
}

#[tauri::command]
async fn save_document(state: EditorState<'_>, save_as: bool) -> Result<Snapshot, String> {
    if !save_as && let Some(saved) = with_workspace(&state, Workspace::save_existing)? {
        return Ok(saved);
    }
    let prepared = with_workspace(&state, |workspace| Ok(workspace.prepare_save()))?;
    let path = save_destination(&prepared).await;
    with_workspace(&state, |workspace| {
        workspace.finish_save(&prepared, path.as_deref())
    })
}

async fn save_destination(prepared: &crate::PreparedSave) -> Option<std::path::PathBuf> {
    let (filter, extension) = if prepared.native {
        ("TINA Circuit", "tsc")
    } else {
        ("TIARA Macro", "tsm")
    };
    rfd::AsyncFileDialog::new()
        .add_filter(filter, &[extension])
        .set_file_name(&prepared.name)
        .save_file()
        .await
        .map(|file| {
            let path = file.path();
            if path.extension().is_none() {
                path.with_extension(extension)
            } else {
                path.to_path_buf()
            }
        })
}

#[tauri::command]
async fn save_all_documents(
    window: tauri::WebviewWindow,
    state: EditorState<'_>,
) -> Result<Snapshot, String> {
    let requests = with_workspace(&state, |workspace| Ok(workspace.prepare_save_all()))?;
    for prepared in requests {
        let path = if let Some(path) = prepared.path() {
            path.to_path_buf()
        } else {
            let Some(path) = save_destination(&prepared).await else {
                break;
            };
            path
        };
        with_workspace(&state, |workspace| {
            workspace.finish_save(&prepared, Some(&path))
        })?;
        // A circuit may be in any editor group. Listeners filter by document.
        docking::refresh(&window, prepared.document_id());
    }
    snapshot(state)
}

#[tauri::command]
async fn close_document(state: EditorState<'_>) -> Result<Snapshot, String> {
    let prepared = with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        Ok(workspace.prepare_close())
    })?;
    let approved = settle_close(&state, &prepared).await?;
    with_workspace(&state, |workspace| {
        workspace.finish_close(&prepared, approved)
    })
}

#[tauri::command]
async fn close_all_documents(state: EditorState<'_>) -> Result<Snapshot, String> {
    let prepared = with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        Ok(workspace.prepare_close_all())
    })?;
    let approved = settle_close(&state, &prepared).await?;
    with_workspace(&state, |workspace| {
        workspace.finish_close(&prepared, approved)
    })
}

async fn settle_close(
    state: &EditorState<'_>,
    prepared: &crate::PreparedClose,
) -> Result<bool, String> {
    for save in &prepared.saves {
        let answer = rfd::AsyncMessageDialog::new()
            .set_title("Unsaved circuit")
            .set_description(format!("Save changes to {} before closing?\n\nYes: Save\nNo: Discard\nCancel: Keep the circuit open", save.name))
            .set_buttons(rfd::MessageButtons::YesNoCancel).show().await;
        match answer {
            rfd::MessageDialogResult::Yes => {
                let path = if let Some(path) = save.path() {
                    path.to_path_buf()
                } else {
                    let Some(path) = save_destination(save).await else {
                        return Ok(false);
                    };
                    path
                };
                with_workspace(state, |workspace| workspace.finish_save(save, Some(&path)))?;
            }
            rfd::MessageDialogResult::No => {}
            _ => return Ok(false),
        }
    }
    Ok(true)
}

#[tauri::command]
fn netlist(state: EditorState<'_>) -> Result<String, String> {
    with_editor(&state, |editor| Ok(editor.netlist()))
}

#[tauri::command]
fn operating_point(state: EditorState<'_>) -> Result<String, String> {
    with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        workspace.active_mut().operating_point()
    })
}

fn initialize_preferences(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let instruments = app.path().app_config_dir()?.join("instruments");
    app.manage(pcb_design::Store::new(
        app.path().app_config_dir()?.join("pcb-setup.json"),
    ));
    app.manage(std::sync::Arc::new(Mutex::new(
        crate::instrument_preferences::Store::new(instruments),
    )));
    let settings = tiara_core::editor_settings::settings_path();
    let installation = with_library(&app.state::<Mutex<ComponentLibrary>>(), |library| {
        Ok(library.root())
    })?;
    app.manage(editor_folders::Folders::new(
        &settings,
        installation.as_deref(),
        &std::env::temp_dir(),
    ));
    let preferences = crate::EditorPreferences::read(&settings);
    autosave::initialize(app, &preferences.schematic_options())?;
    let pcb_library = preferences.pcb_library().to_owned();
    let faults_enabled = preferences.analysis_switch(crate::AnalysisSwitch::Faults);
    let bom_headings = preferences.bom_headings();
    app.manage(crate::editor::measurement_options::HardwareState::default());
    let path = app.path().app_config_dir()?.join("result-preferences.json");
    app.manage(Mutex::new(crate::ResultPreferences::new(
        tiara_core::user_settings::UserSettings::read(&path),
    )));
    let rules_path = app.path().app_config_dir()?.join("erc-preferences.json");
    let analysis_path = app.path().app_config_dir()?.join("analysis-options.json");
    let analysis = crate::AnalysisOptionsState::new(tiara_core::user_settings::UserSettings::read(
        &analysis_path,
    ));
    let import_path = app
        .path()
        .app_config_dir()?
        .join(tiara_core::user_settings::FILE);
    with_workspace(&app.state::<Mutex<Workspace>>(), |workspace| {
        workspace.configure_pcb_library(&pcb_library);
        workspace.configure_faults(faults_enabled);
        workspace.configure_bom_headings(bom_headings);
        workspace.configure_tsc_compression(preferences.tsc_compression());
        workspace.configure_rules(&rules_path);
        workspace.analysis_workers.preference = analysis.parallelism();
        workspace.analysis_workers.matrix_compilation = analysis.matrix_compilation();
        workspace.configure_transient_integration(analysis.transient_integration()?);
        workspace.configure_analysis_erc(analysis.erc_options().clone());
        workspace.configure_ltspice_import(&import_path);
        preferences.restore_workspace(workspace);
        Ok(())
    })?;
    app.manage(Mutex::new(preferences));
    app.manage(Mutex::new(analysis));
    Ok(())
}

/// Starts the optional desktop shell.
///
/// # Errors
/// Returns the Tauri startup or event-loop error.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            initialize_preferences(app)?;
            app.manage(interpreter::Session::with_design_path(
                app.path().app_config_dir()?.join("design-numerical.json"),
            ));
            app.manage(parts::Store::new(
                app.path().app_local_data_dir()?.join("symbols-v1"),
            ));
            app.manage(templates::Store(
                app.path().app_local_data_dir()?.join("templates-v1"),
            ));
            Ok(())
        })
        .manage(Mutex::new(Workspace::default()))
        .manage(crate::editor::fpga::Store::default())
        .manage(Mutex::new(crate::DrawingPreferencesState::default()))
        .manage(Mutex::new(crate::AnalysisModeState::default()))
        .manage(Mutex::new(crate::NetlistEditorState::default()))
        .manage(python_shell::Store::default())
        .manage(serial_monitor::Store::default())
        .manage(Mutex::new(crate::tina_import::State::default()))
        .manage(Mutex::new(crate::library::component_bar::Store::default()))
        .manage(Mutex::new(crate::printer_setup::PrinterSetupState::<
            crate::native_printer_setup::PrinterSettings,
        >::default()))
        .manage(Mutex::new(crate::SteadyStateState::default()))
        .manage(Mutex::new(crate::InteractiveOptionsState::default()))
        .manage(flowchart::Store::default())
        .manage(gerber::Store::default())
        .manage(docking::PanelWindows::default())
        .manage(docking::InstrumentWindows::default())
        .manage(msjs::Store::default())
        .manage(proteus::Store::default())
        .manage(ExitPending::default())
        .manage(Mutex::new(ComponentLibrary::from_environment()))
        .invoke_handler(|invoke| docking::dispatch(invoke, COMMAND_HANDLER))
        .on_window_event(guard_window_close)
        .on_page_load(|view, payload| {
            if view.label() == "main" && payload.event() == tauri::webview::PageLoadEvent::Started {
                docking::close_children(view.app_handle());
                view.state::<python_shell::Store>().reset();
                view.state::<serial_monitor::Store>().reset();
            }
        })
        .run(tauri::generate_context!())
}

const COMMAND_HANDLER: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
    docking::dock_open,
    docking::instrument_message,
    docking::dock_snapshot,
    docking::dock_edit,
    docking::preview_schematic_route,
    docking::dock_save,
    docking::dock_done,
    templates::schematic_templates,
    select_text_save_as,
    write_text_equation,
    open_text_equation,
    open_equation_document,
    save_equation_document,
    equation_export::export_equation_drawing,
    equation_export::mathcad::equation_capabilities,
    equation_export::mathcad::export_equation_mathcad,
    equation_clipboard::copy_equation_drawing,
    help_equation_editor,
    interpreter::open_interpreter,
    interpreter::numerical::open_numerical_format,
    interpreter::numerical::change_numerical_format,
    interpreter::apply_interpreter_values,
    interpreter::discard_interpreter_values,
    interpreter::open_interpreter_drawing,
    interpreter::change_interpreter_drawing,
    interpreter::save_interpreter,
    interpreter::new_interpreter,
    interpreter::interpreter_dirty,
    interpreter::run_interpreter,
    interpreter::interpreter_symbols,
    interpreter::test_interpreter_signal,
    interpreter::stop_interpreter,
    interpreter::translate_equation,
    interpreter::help_interpreter,
    symbol_font_resource,
    netlist_editor::netlist_editor_dialog,
    netlist_dock::dock_netlist_editor,
    printer_setup::netlist_printer_setup,
    netlist_print::netlist_print,
    analysis_options_dialog,
    analysis_mode::analysis_mode_dialog,
    analysis_mode::help_analysis_mode,
    select_atmel_studio_folder,
    help_analysis_options,
    open_insert_text,
    open_edit_text,
    open_schematic_link,
    preview_insert_text,
    change_insert_text,
    help_insert_text,
    copy_insert_text,
    paste_insert_text,
    last_component,
    open_global_parameters,
    change_global_parameters,
    open_spice_commands,
    change_spice_commands,
    execute_spice_commands,
    back_annotate,
    converter_dialog,
    ltspice_import,
    tina_import::tina_library_import,
    component_bar::component_bar,
    component_explorer,
    steady_state_dialog,
    interactive_options_dialog,
    help_interactive_options,
    pcb_library,
    select_pcb_library,
    open_analysis_parameters,
    analysis_parameter_preset,
    change_analysis_parameters,
    open_drawing_preferences,
    change_drawing_preferences,
    open_spice_export,
    close_spice_export,
    export_spice,
    auto_wire,
    toggle_auto_wire,
    schematic_locked,
    toggle_schematic_lock,
    exam_manager,
    crate::editor::measurement_options::hardware::fault_mapping::read_fault_mapping,
    crate::editor::measurement_options::hardware::fault_mapping::map_exam_fault,
    lesson::lesson,
    filter_design::check_filter_design,
    filter_design::import_filter_dtb,
    filter_design::export_filter_dtb,
    design_tool::design_tool_open,
    design_tool::design_tool_preview,
    design_tool::design_tool_apply,
    filter_design::create_filter_schematic,
    filter_design::export_filter_macro,
    python_shell::open_python_shell,
    python_shell::python_shell_file,
    python_shell::python_shell_run,
    python_shell::python_shell_stop,
    python_shell::python_shell_place,
    python_shell::close_python_shell,
    serial_monitor::open_serial_monitor,
    serial_monitor::serial_monitor_action,
    serial_monitor::load_serial_sequence,
    serial_monitor::close_serial_monitor,
    logic_design::analyze_logic_design,
    logic_design::create_logic_schematic,
    page_layout,
    wire_ids,
    analysis_switch,
    toggle_wire_ids,
    editor_language,
    ac_base_function,
    set_ac_base_function,
    schematic_editor_options,
    editor_folders::editor_folders,
    editor_folders::editor_folder_action,
    autosave::autosave_history,
    autosave::recover_autosave,
    set_schematic_editor_options,
    save_editor_color_schemes,
    help_editor_options,
    select_editor_language,
    select_normal_view,
    select_schematic_view,
    select_page_layout_view,
    open_print_preview,
    layout_print_preview,
    validate_print_preview,
    close_print_preview,
    page_setup,
    change_page_setup,
    application_info,
    open_finder,
    change_finder_input,
    search_finder,
    select_finder,
    finder_key,
    insert_finder,
    close_finder,
    help_finder,
    export_finder,
    open_materials,
    create_materials,
    close_materials,
    validate_materials_print,
    help_materials,
    export_materials,
    open_source_repository,
    open_website,
    close_application,
    check_electrical_rules,
    help_rules,
    change_rules_options,
    close_electrical_rules,
    select_rules_result,
    enter_macro_scope,
    leave_macro_scope,
    export_macro,
    export_tina_circuit,
    graphics::insert_graphics,
    macro_wizard::begin_symbol_edit,
    macro_wizard::begin_macro_properties,
    macro_wizard::preview_macro_properties,
    macro_wizard::commit_macro_properties,
    macro_wizard::commit_symbol_edit,
    macro_wizard::begin_block_wizard,
    macro_wizard::preview_block,
    macro_wizard::stage_block,
    macro_wizard::begin_insert_macro,
    ibis::begin_ibis_import,
    ibis::inspect_ibis_receiver,
    ibis::stage_ibis_receiver,
    macro_wizard::browse_macro_source,
    macro_wizard::download_macro_source,
    macro_wizard::select_macro_member,
    macro_wizard::current_macro_source,
    macro_wizard::refresh_spice_link,
    macro_wizard::macro_shapes,
    macro_wizard::preview_macro,
    macro_wizard::save_new_macro,
    macro_wizard::place_new_macro,
    macro_wizard::discard_macro_wizard,
    title_blocks::begin_title_block,
    title_blocks::commit_title_block,
    title_blocks::discard_title_block,
    reconciliation::begin_reconciliation,
    reconciliation::pick_reconciliation,
    reconciliation::stage_reconciliation,
    reconciliation::commit_reconciliation,
    reconciliation::discard_reconciliation,
    altium_export::export_altium_schematic,
    pcb_design::pcb_design,
    pcb_export::export_pcb,
    schematic_xml::export_schematic_xml,
    schematic_xml::import_schematic_xml,
    schematic_xml::finish_xml_translation,
    kicad_import::import_kicad_schematic,
    schematic_image::import_schematic_image,
    picture_export::export_schematic_picture,
    set_optimization_target,
    set_control_object,
    symbolic_transfer,
    symbolic_dc,
    semi_symbolic_dc,
    symbolic_transient,
    digital_steps,
    run_digital_timing,
    debug_hdl,
    system_verilog::run_system_verilog,
    system_verilog::load_system_verilog,
    system_verilog::save_system_verilog,
    open_digital_timing,
    help_digital_timing,
    algebraic_transfer,
    dc_optimization,
    open_ac_optimization,
    open_temperature_optimization,
    cancel_temperature_optimization,
    temperature_optimization,
    cancel_ac_optimization,
    ac_optimization,
    current_symbolic_expression,
    poles_and_zeros,
    component_properties,
    pwl_signal_options,
    preview_component_signal,
    preview_draft_source,
    parts::add_part_library,
    parts::http::http_library,
    parts::find_library_parts,
    parts::symbol_libraries,
    parts::library_definition,
    parts::change_symbol_library,
    parts::export_symbol_library,
    parts::preview_library_conversion,
    parts::remove_symbol_library,
    parts::library_part_offset,
    parts::library_part,
    parts::compare_library_footprint,
    parts::inspect_footprint_model,
    parts::footprint_edit::footprint_definition,
    parts::footprint_edit::attachments::choose_footprint_model,
    parts::footprint_edit::attachments::release_footprint_models,
    parts::footprint_edit::attachments::preview_footprint_alignment,
    parts::footprint_edit::preview_footprint_edit,
    parts::footprint_edit::apply_footprint_edit,
    parts::footprint_edit::export_footprint,
    parts::footprint_edit::fpl::fpl_options,
    parts::footprint_edit::fpl::export_fpl,
    parts::footprint_edit::wizard::preview_ic_footprint,
    parts::footprint_edit::wizard::create_ic_footprint,
    parts::footprint_edit::wizard::preview_manual_footprint,
    parts::footprint_edit::wizard::create_manual_footprint,
    parts::resources::verify_part_resource,
    parts::resources::save_part_resource,
    parts::preview_footprint_model,
    parts::check_part_subcircuit,
    parts::select_part_model,
    parts::place_library_part,
    parts::pcb_component::save_pcb_component,
    proteus::open_proteus,
    proteus::model_picker::preview_proteus_model,
    proteus::model_picker::set_proteus_model,
    proteus::model_picker::proteus_operating_point,
    proteus::model_picker::proteus_ac_sweep,
    proteus::model_picker::proteus_transient,
    proteus::convert_proteus,
    proteus::close_proteus,
    msjs::open_msjs,
    msjs::save_msjs_copy,
    msjs::close_msjs,
    flowchart::flowchart,
    flowchart::set_flowchart_draft,
    gerber::open_gerber_layers,
    gerber::close_gerber_layers,
    gerber::set_gerber_dirty,
    gerber::read_gerber_source,
    gerber::update_gerber_source,
    gerber::save_gerber_source,
    gerber::export_gerber_layer,
    open_psg_file,
    save_psg_file,
    open_pwl_signal,
    open_wav_signal,
    convert_wav_signal_path,
    read_wav_signal_audio,
    save_pwl_signal,
    apply_component_properties,
    cancel_component_properties,
    snapshot,
    edit,
    new_document,
    activate_document,
    open_document,
    open_examples,
    save_document,
    save_all_documents,
    close_document,
    close_all_documents,
    netlist,
    operating_point,
    library_snapshot,
    reload_library,
    reread_symbol_database,
    catalogue_search,
    model_preview,
    place_model,
    component_preview,
    place_component,
    analysis_status,
    probe_nodal_voltage,
    save_nodal_table,
    validate_result_print,
    change_result_page,
    open_result_archive,
    stage_result_archive_axis,
    stage_result_archive_figure,
    stage_result_archive_layout,
    stage_result_archive_grid,
    stage_result_archive_visibility,
    stage_result_archive_view,
    stage_result_archive_pens,
    stage_result_archive_text,
    save_result_archive,
    analysis_run,
    cancel_analysis_run,
    analysis_result_wav,
    export_result_wav,
    result_export::export_result,
    result_export::export_result_csd,
    process_result_curves,
    open_noise_analysis,
    accept_noise_analysis,
    cancel_noise_analysis,
    help_noise_analysis,
    run_noise_analysis,
    open_batch_simulation,
    accept_batch_simulation,
    cancel_batch_simulation,
    help_batch_simulation,
    run_batch_simulation,
    open_fourier_series,
    calculate_fourier_series,
    draw_fourier_series,
    cancel_fourier_series,
    open_fourier_spectrum,
    run_fourier_spectrum,
    cancel_fourier_spectrum,
    help_contents,
    help_phasor_vector,
    help_result_drawing_pen,
    prepare_result_text,
    copy_result_image,
    result_clipboard::copy_result_selection,
    result_clipboard::result_clipboard_matches,
    copy_schematic_artwork,
    schematic_picture_preview,
    schematic_picture_properties,
    apply_schematic_picture_properties,
    help_picture_properties,
    place_schematic_picture,
    discard_schematic_picture,
    place_schematic_selection,
    discard_schematic_selection,
    help_result_text,
    result_defaults,
    change_result_defaults,
    result_drawing_pen,
    change_result_drawing_pen,
    validate_curve_presentation,
    validate_axis_presentation,
    choose_axis_font,
    interactive::interactive_status,
    instruments::instrument_action,
    instruments::multimeter_characteristics,
    crate::instrument_preferences::instrument_preferences,
    crate::editor::measurement_options::measurement_options,
    crate::editor::fpga::fpga_project,
    crate::editor::measurement_options::hardware::measurement_hardware,
    interactive::interactive_start,
    interactive::interactive_tick,
    interactive::interactive_stop,
    interactive::interactive_mode
];

fn can_close_immediately(
    window: &tauri::Window,
    prepared: &Result<crate::PreparedClose, String>,
) -> bool {
    // Even a clean workspace needs the exit handler when its paths must be saved.
    prepared.as_ref().is_ok_and(|close| close.saves.is_empty())
        && !window.state::<interpreter::Session>().dirty()
        && window
            .state::<Mutex<crate::EditorPreferences>>()
            .lock()
            .is_ok_and(|preferences| !preferences.resume_workspace())
}

fn guard_window_close(window: &tauri::Window, event: &tauri::WindowEvent) {
    if docking::child_event(window, event) {
        return;
    }
    if matches!(event, tauri::WindowEvent::Destroyed) && window.label() == "main" {
        docking::close_children(window.app_handle());
        window.state::<python_shell::Store>().reset();
        window.state::<serial_monitor::Store>().reset();
        window.state::<autosave::Store>().finish();
        return;
    }
    #[cfg(windows)]
    if matches!(event, tauri::WindowEvent::Focused(true)) && window.label() == "main" {
        let _ = window.emit("tiara:schematic-clipboard", ());
    }
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        request_exit(window, api);
    }
}

fn request_exit(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    if window.state::<ExitPending>().0.load(Ordering::Acquire) {
        api.prevent_close();
        return;
    }
    // Keep unsaved component bar edits open until the user accepts or
    // cancels them. Open checks ExitPending under the same lock.
    let bar_state = window.state::<Mutex<crate::library::component_bar::Store>>();
    let Ok(bar) = bar_state.try_lock() else {
        api.prevent_close();
        return;
    };
    if bar.is_open() {
        api.prevent_close();
        let _ = window.emit("tiara:component-bar-close-before-exit", ());
        return;
    }
    // Hold the editor lock until ExitPending is set. A concurrent editor Open
    // also checks this flag before creating a PCB session.
    let pcb = window.state::<pcb_design::Store>();
    let Ok(board) = pcb.0.try_lock() else {
        api.prevent_close();
        return;
    };
    if board.is_some() {
        api.prevent_close();
        let _ = window.emit("tiara:pcb-close-before-exit", ());
        return;
    }
    let charts = window.state::<flowchart::Store>();
    let Ok(chart) = charts.0.try_lock() else {
        api.prevent_close();
        return;
    };
    if chart.as_ref().is_some_and(|s| s.draft || s.dirty()) {
        api.prevent_close();
        let _ = window.emit_to("main", "tiara:flowchart-close-before-exit", ());
        return;
    }
    // Include unparsed drafts in the close guard. Keep the lock until ExitPending is set.
    let artwork = window.state::<gerber::Store>();
    let Some(preview) = artwork.try_exit_lock() else {
        api.prevent_close();
        return;
    };
    if preview.dirty {
        api.prevent_close();
        let _ = window.emit_to("main", "tiara:gerber-close-before-exit", ());
        return;
    }
    // Hold the editor lock until ExitPending is set. A concurrent editor Open
    // then either belongs to this close request or is rejected by its command.
    let netlist_state = window.state::<Mutex<crate::NetlistEditorState>>();
    let Ok(netlist) = netlist_state.lock() else {
        api.prevent_close();
        return;
    };
    if let Some(info) = netlist.exit_info() {
        api.prevent_close();
        let _ = window.emit("tiara:netlist-close-before-exit", info);
        return;
    }
    if !window
        .state::<python_shell::Store>()
        .begin_exit(window, &window.state::<ExitPending>())
    {
        api.prevent_close();
        return;
    }
    drop(netlist);
    drop(preview);
    drop(chart);
    drop(board);
    drop(bar);
    let interpreter = window.state::<interpreter::Session>();
    if interpreter.busy() {
        window
            .state::<ExitPending>()
            .0
            .store(false, Ordering::Release);
        api.prevent_close();
        return;
    }
    let state = window.state::<Mutex<Workspace>>();
    let prepared = with_workspace(&state, |workspace| {
        workspace.stop_interactive();
        Ok(workspace.prepare_close_all())
    });
    if can_close_immediately(window, &prepared) {
        return;
    }
    api.prevent_close();
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        let result = settle_exit(&window, prepared).await;
        window
            .state::<ExitPending>()
            .0
            .store(false, Ordering::Release);
        // A cancelled Exit can have saved earlier documents. Refresh checkpoints.
        let _ = window.emit("tiara:workspace-refresh", ());
        if let Err(error) = result {
            rfd::AsyncMessageDialog::new()
                .set_title("Cannot close TIARA")
                .set_description(error)
                .show()
                .await;
        }
    });
}

async fn settle_exit(
    window: &tauri::Window,
    prepared: Result<crate::PreparedClose, String>,
) -> Result<(), String> {
    let prepared = prepared?;
    let state = window.state::<Mutex<Workspace>>();
    if settle_close(&state, &prepared).await? {
        if window.state::<interpreter::Session>().dirty() {
            let answer = rfd::AsyncMessageDialog::new()
                .set_title("Unsaved Interpreter program")
                .set_description("Discard your changes to the Interpreter program and exit TIARA?")
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                .await;
            if answer != rfd::MessageDialogResult::Yes {
                return Ok(());
            }
        }
        // Save As in the close prompt may have given an unnamed tab its first path.
        // Never checkpoint a cancelled or stale exit.
        let saved = with_workspace(&state, |workspace| {
            workspace.validate_close(&prepared)?;
            let preferences = window.state::<Mutex<crate::EditorPreferences>>();
            let saved = preferences
                .lock()
                .map_err(|_| "The editor preferences lock failed.".to_owned())?
                .remember_workspace(workspace);
            if saved.is_ok() {
                window.destroy().map_err(|error| error.to_string())?;
            }
            Ok(saved)
        })?;
        if let Err(reason) = saved {
            let answer = rfd::AsyncMessageDialog::new()
                .set_title("Workspace could not be saved")
                .set_description(format!(
                    "{reason}\nExit without updating the list of open circuits?"
                ))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                .await;
            if answer == rfd::MessageDialogResult::Yes {
                with_workspace(&state, |workspace| {
                    workspace.validate_close(&prepared)?;
                    window.destroy().map_err(|error| error.to_string())
                })?;
            }
        }
    }
    Ok(())
}
