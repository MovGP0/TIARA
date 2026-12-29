use super::{EditorState, ExitPending, Ordering, State, with_editor, with_workspace};
use rfd::AsyncFileDialog;
use std::io::Read;
use std::path::Path;

#[derive(serde::Serialize)]
pub(super) struct BenchResult {
    analysis: crate::AnalysisStatus,
    report: String,
}

#[tauri::command]
pub(super) async fn run_system_verilog(
    state: EditorState<'_>,
    owner: String,
    source: String,
    end_time: String,
    top: String,
) -> Result<BenchResult, String> {
    let prepared = with_editor(&state, |editor| {
        if owner != editor.interactive_owner() {
            return Err("The active circuit changed. Reopen the SystemVerilog test bench.".into());
        }
        Ok(editor.prepare_result_archive())
    })?;
    let ((prepared, pages), report) = tauri::async_runtime::spawn_blocking(move || {
        prepared.system_verilog(&source, &top, &end_time)
    })
    .await
    .map_err(|why| why.to_string())??;
    let analysis = with_editor(&state, |editor| {
        editor.finish_result_archive(&prepared, pages)
    })?;
    Ok(BenchResult { analysis, report })
}

const MAX_BYTES: usize = 256 * 1024;

fn picker() -> AsyncFileDialog {
    AsyncFileDialog::new().add_filter("SystemVerilog", &["sv"])
}

fn available(exiting: &ExitPending) -> Result<(), String> {
    if exiting.0.load(Ordering::Acquire) {
        return Err("Complete the application close question first.".into());
    }
    Ok(())
}

fn validate(source: &str) -> Result<(), String> {
    if source.len() > MAX_BYTES {
        return Err("SystemVerilog source exceeds 256 KiB.".into());
    }
    if source.contains('\0') {
        return Err("Use UTF-8 SystemVerilog text without NUL characters.".into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|why| why.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|why| why.to_string())?;
    if bytes.len() > MAX_BYTES {
        return Err("SystemVerilog source exceeds 256 KiB.".into());
    }
    let source = String::from_utf8(bytes).map_err(|_| "Use a UTF-8 SystemVerilog file.")?;
    validate(&source)?;
    Ok(source)
}

#[tauri::command]
pub(super) async fn load_system_verilog(
    exiting: State<'_, ExitPending>,
) -> Result<Option<String>, String> {
    available(&exiting)?;
    let Some(file) = picker().pick_file().await else {
        return Ok(None);
    };
    let text = tauri::async_runtime::spawn_blocking(move || read(file.path()))
        .await
        .map_err(|why| why.to_string())??;
    available(&exiting)?;
    Ok(Some(text))
}

fn save(workspace: &crate::Workspace, path: &Path, source: &str) -> Result<(), String> {
    validate(source)?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sv"))
    {
        return Err("Choose a SystemVerilog file with the .sv extension.".into());
    }
    workspace.protect_output_path(path)?;
    tiara_formats::atomic_file::write(path, source.as_bytes()).map_err(|why| why.to_string())
}

#[tauri::command]
pub(super) async fn save_system_verilog(
    state: EditorState<'_>,
    exiting: State<'_, ExitPending>,
    source: String,
) -> Result<bool, String> {
    available(&exiting)?;
    validate(&source)?;
    let Some(file) = picker().set_file_name("Bench.sv").save_file().await else {
        return Ok(false);
    };
    available(&exiting)?;
    with_workspace(&state, |workspace| save(workspace, file.path(), &source))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{MAX_BYTES, read, save};

    #[test]
    fn system_verilog_files_preserve_source_and_reject_bad_inputs()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("bench.sv");
        let text = "// 🌀\r\nmodule m; endmodule\r\n";
        let workspace = crate::Workspace::default();
        save(&workspace, &path, text)?;
        assert_eq!(read(&path)?, text);
        assert!(save(&workspace, &path, "binary\0input").is_err());
        assert!(save(&workspace, &path, &"a".repeat(MAX_BYTES + 1)).is_err());
        assert!(save(&workspace, &path.with_extension("tsm"), text).is_err());
        assert_eq!(read(&path)?, text);
        std::fs::write(&path, [0xff])?;
        assert!(read(&path).is_err());
        std::fs::write(&path, vec![b'a'; MAX_BYTES + 1])?;
        assert!(read(&path).is_err());
        Ok(())
    }
}
