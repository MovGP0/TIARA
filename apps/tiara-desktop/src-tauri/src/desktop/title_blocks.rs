//! Insert and edit a title block without trusting the webview with template data.
use super::{
    EditorPreferenceState, EditorState, LibraryState, page_setup, with_editor, with_library,
    with_snapshot, with_workspace,
};
use crate::editor::TitleDraft;
use std::io::Read;
use std::path::Path;

fn read(path: &Path) -> Result<Vec<String>, String> {
    let file = std::fs::File::open(path)
        .map_err(|why| format!("Cannot open {}: {why}", path.display()))?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Choose a title block template file.".into());
    }
    let mut bytes = Vec::new();
    file.take(u64::try_from(tiara_format_tbt::text::MAX_BYTES).map_err(|e| e.to_string())? + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    tiara_format_tbt::decode_lines(&bytes).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn begin_title_block(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    library: LibraryState<'_>,
    owner: String,
    id: Option<u32>,
) -> Result<Option<TitleDraft>, String> {
    let page = page_setup(preferences)?.setup;
    let source = with_editor(&state, |editor| editor.title_source(&owner, id, page))?;
    let template = if id.is_none() {
        let format = tiara_format_tbt::FORMAT;
        let mut picker = rfd::AsyncFileDialog::new()
            .set_title("Insert title block")
            .add_filter(format.name, format.extensions);
        if let Some(home) = with_library(&library, |lib| Ok(lib.root()))? {
            picker = picker.set_directory(home);
        }
        let Some(file) = picker.pick_file().await else {
            return Ok(None);
        };
        Some(
            tauri::async_runtime::spawn_blocking(move || read(file.path()))
                .await
                .map_err(|e| e.to_string())??,
        )
    } else {
        None
    };
    with_editor(&state, |editor| editor.begin_title(source, template)).map(Some)
}

#[tauri::command]
pub fn commit_title_block(
    state: EditorState<'_>,
    preferences: EditorPreferenceState<'_>,
    owner: String,
    token: String,
    values: Vec<String>,
    alignment: u8,
) -> Result<crate::Snapshot, String> {
    let page = page_setup(preferences)?.setup;
    with_snapshot(&state, |editor| {
        editor.commit_title(&owner, &token, page, &values, alignment)
    })
}

#[tauri::command]
pub fn discard_title_block(state: EditorState<'_>, token: String) -> Result<(), String> {
    with_workspace(&state, |workspace| {
        workspace.discard_title(&token);
        Ok(())
    })
}
