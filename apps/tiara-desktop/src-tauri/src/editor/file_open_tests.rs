use super::*;
use crate::editor::{AnalysisRequest, Edit};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::schematic_document::{Point, Sheet};

static NEXT_TREE: AtomicU64 = AtomicU64::new(1);

struct FolderTree {
    root: PathBuf,
}

impl FolderTree {
    fn new() -> Result<Self, String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../../.temp/open-examples-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|error| error.to_string())?
                .as_nanos(),
            NEXT_TREE.fetch_add(1, Ordering::Relaxed)
        ));
        for name in ["explicit", "beside/Examples", "installation/Examples"] {
            std::fs::create_dir_all(root.join(name)).map_err(|error| error.to_string())?;
        }
        std::fs::write(root.join("not-a-directory"), "test").map_err(|error| error.to_string())?;
        Ok(Self { root })
    }
}

impl Drop for FolderTree {
    fn drop(&mut self) {
        // Remove only this test's named entries, without recursive deletion.
        for file in ["not-a-directory", "example.tsm", "same.tsm"] {
            let _ = std::fs::remove_file(self.root.join(file));
        }
        for directory in [
            "explicit",
            "beside/Examples",
            "beside",
            "installation/Examples",
            "installation",
        ] {
            let _ = std::fs::remove_dir(self.root.join(directory));
        }
        let _ = std::fs::remove_dir(&self.root);
    }
}

#[test]
fn explicit_examples_override_is_authoritative_and_never_changes_process_environment()
-> Result<(), String> {
    let tree = FolderTree::new()?;
    let explicit = tree.root.join("explicit");
    let executable = tree.root.join("beside/app.exe");
    let installation = tree.root.join("installation");
    assert_eq!(
        examples_folder_from(Some(&explicit), Some(&executable), Some(&installation)),
        Some(explicit)
    );
    for invalid in ["missing", "not-a-directory"] {
        assert!(
            examples_folder_from(
                Some(&tree.root.join(invalid)),
                Some(&executable),
                Some(&installation)
            )
            .is_none()
        );
    }
    Ok(())
}

#[test]
fn executable_side_examples_precede_the_optional_installed_examples_fallback() -> Result<(), String>
{
    let tree = FolderTree::new()?;
    let executable = tree.root.join("beside/app.exe");
    let installation = tree.root.join("installation");
    assert_eq!(
        examples_folder_from(None, Some(&executable), Some(&installation)),
        Some(tree.root.join("beside/Examples"))
    );
    assert_eq!(
        examples_folder_from(None, None, Some(&installation)),
        Some(installation.join("Examples"))
    );
    assert!(examples_folder_from(None, None, None).is_none());
    assert!(examples_folder_from(None, Some(&tree.root.join("missing/app.exe")), None).is_none());
    Ok(())
}

#[test]
fn cancelled_or_failed_open_keeps_the_current_circuit_history_and_results() -> Result<(), String> {
    let tree = FolderTree::new()?;
    let mut editor = Editor::default();
    editor.example();
    let numeric = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = numeric.execute()?;
    editor.finish_analysis(&numeric, result)?;
    let prepared = editor.prepare_file_open();
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let analysis = serde_json::to_value(editor.analysis_status()).unwrap();
    assert_eq!(
        serde_json::to_value(editor.finish_file_open(&prepared, None)?).unwrap(),
        before
    );
    assert!(
        editor
            .finish_file_open(&prepared, Some(&tree.root.join("missing.tsm")))
            .is_err()
    );
    assert!(
        editor
            .finish_file_open(&prepared, Some(&tree.root.join("not-a-directory")))
            .is_err()
    );
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        analysis
    );
    Ok(())
}

#[test]
fn normal_selection_does_not_block_a_real_file_open_and_success_resets_document_state()
-> Result<(), String> {
    let tree = FolderTree::new()?;
    let path = tree.root.join("example.tsm");
    let mut source = Editor::default();
    source.sheet.place("C", Point::new(10, 10));
    source.save(&path)?;
    let mut editor = Editor::default();
    editor.example();
    let id = editor.sheet.document().parts()[1].id.number();
    editor.set_optimization_target(Some(id))?;
    editor.set_control_object(Some(id))?;
    let numeric = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = numeric.execute()?;
    editor.finish_analysis(&numeric, result)?;
    let prepared = editor.prepare_file_open();
    editor.edit(Edit::SelectAll {})?;
    let result = editor.finish_file_open(&prepared, Some(&path))?;
    assert_eq!(result.parts.len(), 1);
    assert_eq!(result.parts[0].kind, "C");
    assert!(result.optimization_target.is_none() && result.control_object.is_none());
    assert!(!result.modified && !result.can_undo && !result.can_redo);
    assert!(editor.analysis_status().pages.is_empty());
    assert!(!editor.analysis_status().can_repeat);
    Ok(())
}

#[test]
fn content_scope_or_document_replacement_refuses_a_stale_destructive_open() -> Result<(), String> {
    let tree = FolderTree::new()?;
    let path = tree.root.join("same.tsm");
    let mut editor = Editor::default();
    editor.example();
    editor.save(&path)?;
    let contents = editor.sheet.project_document();
    let prepared = editor.prepare_file_open();
    editor.open(&path)?;
    assert!(contents.same_contents(&editor.sheet.project_document()));
    assert!(
        editor
            .finish_file_open(&prepared, Some(&path))
            .unwrap_err()
            .contains("changed")
    );
    let prepared = editor.prepare_file_open();
    editor.edit(Edit::SelectAll {})?;
    editor.edit(Edit::Move { dx: 1, dy: 0 })?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    assert!(editor.finish_file_open(&prepared, Some(&path)).is_err());
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert!(editor.finish_file_open(&prepared, None).is_ok());
    let mut body = Sheet::default();
    body.place("R", Point::new(1, 1));
    let macro_id = editor.sheet.place("Macro", Point::new(30, 30));
    editor
        .sheet
        .set_macro_body(macro_id, body.project_document());
    let prepared = editor.prepare_file_open();
    editor.sheet.select(macro_id, false);
    editor.enter_macro_scope()?;
    assert!(editor.finish_file_open(&prepared, Some(&path)).is_err());
    Ok(())
}
