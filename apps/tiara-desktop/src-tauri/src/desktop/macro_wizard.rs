//! Native file handles are selected by the user. The webview holds a session token.
#[path = "macro_download.rs"]
mod download;
#[cfg(all(test, feature = "ipc-tests"))]
#[path = "macro_download_ipc.rs"]
mod download_ipc;
#[cfg(all(test, feature = "ipc-tests"))]
mod hdl_ipc;
#[cfg(all(test, feature = "ipc-tests"))]
#[path = "linked_spice_ipc.rs"]
mod linked_ipc;
#[cfg(all(test, feature = "ipc-tests"))]
#[path = "macro_properties_ipc.rs"]
mod properties_ipc;
use super::{EditorState, with_editor, with_snapshot, with_workspace};
use crate::editor::macro_wizard::block::{BlockDraft, BlockSpec, SymbolDraft};
use crate::editor::macro_wizard::properties;
use crate::editor::{
    ModelPreview, Snapshot,
    macro_wizard::{Draft, Loaded, Placement, SavedMacro, Shape, Spec},
};
use tiara_core::{macro_file, schematic_document::Point};

#[tauri::command]
pub fn begin_macro_properties(
    state: EditorState<'_>,
    owner: String,
    id: u32,
) -> Result<properties::Draft, String> {
    with_editor(&state, |editor| editor.begin_macro_properties(&owner, id))
}

#[tauri::command]
pub fn preview_macro_properties(
    state: EditorState<'_>,
    spec: properties::Spec,
) -> Result<ModelPreview, String> {
    with_editor(&state, |editor| editor.preview_macro_properties(&spec))
}

#[tauri::command]
pub fn commit_macro_properties(
    state: EditorState<'_>,
    spec: properties::Spec,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| editor.commit_macro_properties(&spec))
}

#[tauri::command]
pub fn begin_symbol_edit(
    state: EditorState<'_>,
    owner: String,
    id: u32,
) -> Result<SymbolDraft, String> {
    with_editor(&state, |editor| editor.begin_symbol_edit(&owner, id))
}

#[tauri::command]
pub fn commit_symbol_edit(
    state: EditorState<'_>,
    token: String,
    spec: BlockSpec,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| editor.commit_symbol_edit(&token, &spec))
}

#[tauri::command]
pub fn begin_block_wizard(state: EditorState<'_>, owner: String) -> Result<BlockDraft, String> {
    with_editor(&state, |editor| editor.begin_block(&owner))
}

#[tauri::command]
pub fn preview_block(
    state: EditorState<'_>,
    token: String,
    spec: BlockSpec,
) -> Result<ModelPreview, String> {
    with_editor(&state, |editor| editor.block_preview(&token, &spec, false))
}

#[tauri::command]
pub fn stage_block(
    state: EditorState<'_>,
    token: String,
    spec: BlockSpec,
) -> Result<ModelPreview, String> {
    with_editor(&state, |editor| editor.block_preview(&token, &spec, true))
}

#[tauri::command]
pub async fn begin_insert_macro(
    state: EditorState<'_>,
    owner: String,
) -> Result<Option<Placement>, String> {
    let context = with_editor(&state, |editor| editor.wizard_context(&owner))?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Insert TIARA macro")
        .add_filter("TIARA macro", &[macro_file::EXTENSION])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let saved = tauri::async_runtime::spawn_blocking(move || {
        SavedMacro::read(file.path()).map_err(|why| format!("{} - {why}", file.file_name()))
    })
    .await
    .map_err(|e| e.to_string())??;
    with_editor(&state, |editor| editor.start_insert_macro(context, saved)).map(Some)
}

async fn choose_spice<R: tauri::Runtime>(window: &tauri::Window<R>) -> Option<std::path::PathBuf> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(picker) = window.try_state::<linked_ipc::Picker>() {
            return picker.choose();
        }
    }
    rfd::AsyncFileDialog::new()
        .set_parent(window)
        .set_title("Choose SPICE library to copy into this draft")
        .add_filter(
            "SPICE libraries",
            &["lib", "mod", "cir", "sp", "spice", "sub"],
        )
        .pick_file()
        .await
        .map(|file| file.path().to_owned())
}

#[tauri::command]
pub async fn refresh_spice_link<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    owner: String,
    id: u32,
) -> Result<Option<Snapshot>, String> {
    let target = with_editor(&state, |editor| editor.spice_target(&owner, id))?;
    let Some(path) = choose_spice(&window).await else {
        return Ok(None);
    };
    let update = tauri::async_runtime::spawn_blocking(move || target.read(&path))
        .await
        .map_err(|why| why.to_string())??;
    with_snapshot(&state, |editor| editor.apply_spice_refresh(update)).map(Some)
}

#[tauri::command]
pub fn current_macro_source(state: EditorState<'_>, owner: String) -> Result<Draft, String> {
    with_editor(&state, |editor| editor.current_macro_source(&owner))
}

#[tauri::command]
pub fn select_macro_member(
    state: EditorState<'_>,
    token: String,
    index: usize,
) -> Result<Draft, String> {
    with_editor(&state, |editor| editor.select_macro_member(&token, index))
}

async fn request_model<R: tauri::Runtime>(
    window: &tauri::Window<R>,
    target: download::Target,
) -> Result<Option<Loaded>, String> {
    #[cfg(all(test, feature = "ipc-tests"))]
    {
        use tauri::Manager;
        if let Some(server) = window.try_state::<download_ipc::Server>() {
            return server.request();
        }
    }
    let result = rfd::AsyncMessageDialog::new()
        .set_parent(window)
        .set_title("Download a SPICE model?")
        .set_description(format!(
            "TIARA will contact this address and read a SPICE file or ZIP archive.\n\n{}\n\nOnly continue if you trust this source. Saving embeds a copy of the selected model file in your macro.",
            target.display()
        ))
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        .await;
    if result != rfd::MessageDialogResult::Ok {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (name, bytes) = target.fetch()?;
        Loaded::downloaded(name, &bytes).map(Some)
    })
    .await
    .map_err(|_| "The model download stopped unexpectedly.".to_owned())?
}

#[tauri::command]
pub async fn download_macro_source<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: EditorState<'_>,
    owner: String,
    url: String,
) -> Result<Option<Draft>, String> {
    let context = with_editor(&state, |editor| editor.wizard_context(&owner))?;
    let target = download::Target::parse(&url)?;
    let Some(loaded) = request_model(&window, target).await? else {
        return Ok(None);
    };
    with_editor(&state, |editor| editor.start_wizard(context, loaded)).map(Some)
}

#[tauri::command]
pub async fn browse_macro_source(
    state: EditorState<'_>,
    owner: String,
) -> Result<Option<Draft>, String> {
    let context = with_editor(&state, |editor| editor.wizard_context(&owner))?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Choose a macro source")
        .add_filter(
            "Verilog and VHDL designs, SPICE models, ZIP archives and schematics",
            &[
                "v", "sv", "vhd", "vhdl", "lib", "mod", "cir", "sp", "spice", "sub", "zip", "tsm",
                "tsc",
            ],
        )
        .add_filter("Schematics", &["tsm", "tsc"])
        .add_filter("VHDL designs", &["vhd", "vhdl"])
        .add_filter("Verilog and SystemVerilog designs", &["v", "sv"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let loaded = tauri::async_runtime::spawn_blocking(move || {
        Loaded::read(file.path()).map_err(|why| format!("{} - {why}", file.file_name()))
    })
    .await
    .map_err(|e| e.to_string())??;
    with_editor(&state, |editor| editor.start_wizard(context, loaded)).map(Some)
}

#[tauri::command]
pub fn macro_shapes(
    state: EditorState<'_>,
    library: super::LibraryState<'_>,
    token: String,
    choice: usize,
) -> Result<Vec<Shape>, String> {
    let mut shapes = with_editor(&state, |editor| editor.wizard_shapes(&token, choice))?;
    super::with_library(&library, |catalogue| {
        catalogue.describe_macro_shapes(&mut shapes);
        Ok(shapes)
    })
}

#[tauri::command]
pub fn preview_macro(state: EditorState<'_>, spec: Spec) -> Result<ModelPreview, String> {
    with_editor(&state, |editor| editor.wizard_preview(&spec))
}

#[tauri::command]
pub async fn save_new_macro(
    state: EditorState<'_>,
    spec: Spec,
) -> Result<Option<ModelPreview>, String> {
    with_editor(&state, |editor| editor.wizard_preview(&spec))?;
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Save TIARA macro")
        .add_filter("TIARA macro", &["tsm"])
        .set_file_name(format!("{}.tsm", spec.name))
        .save_file()
        .await
    else {
        return Ok(None);
    };
    let path = macro_file::with_extension(file.path());
    with_workspace(&state, |workspace| {
        workspace.protect_output_path(&path)?;
        workspace.active_mut().save_wizard(&spec, &path).map(Some)
    })
}

#[tauri::command]
pub fn place_new_macro(
    state: EditorState<'_>,
    token: String,
    at: Point,
) -> Result<Snapshot, String> {
    with_snapshot(&state, |editor| editor.place_wizard(&token, at))
}

#[tauri::command]
pub fn discard_macro_wizard(state: EditorState<'_>, token: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.discard_wizard(&token);
        Ok(())
    })
}
