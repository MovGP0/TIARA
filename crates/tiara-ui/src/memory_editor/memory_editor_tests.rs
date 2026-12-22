use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
struct FakeHost {
    executable_path: PathBuf,
}

impl MemoryEditorHost for FakeHost {
    fn executable_path(&self) -> io::Result<PathBuf> {
        Ok(self.executable_path.clone())
    }
}

#[test]
fn form_create_configures_files_snapshots_memory_and_builds_the_grid() -> io::Result<()> {
    let executable_path = PathBuf::from("installation").join("tina.exe");
    let host = FakeHost {
        executable_path: executable_path.clone(),
    };
    let mut editor = MemoryEditor::new(vec![0x12, 0x34], NumericMode::Hexadecimal);

    editor.on_create(&host)?;

    assert!(editor.is_created());
    assert!(editor.file_controls_enabled());
    assert!(editor.file_controls_visible());
    assert_eq!(editor.file_dialog_filter(), TEXT_FILE_FILTER);
    assert_eq!(
        editor.file_dialog_default_extension(),
        TEXT_FILE_DEFAULT_EXTENSION
    );
    assert_eq!(editor.remembered_directory(), executable_path.parent());
    assert_eq!(editor.working_words(), &[0x12, 0x34]);
    assert_eq!(editor.grid_values(), &["12", "34"]);
    assert_eq!(editor.active_cell(), None);
    assert_eq!(editor.help_context(), 0x4a6);
    Ok(())
}

#[test]
fn form_show_selects_the_first_value_cell() {
    let mut editor = MemoryEditor::new(vec![1], NumericMode::Decimal);

    drop(editor.update(Message::Shown));

    assert_eq!(editor.active_cell(), Some(GridCell { column: 1, row: 1 }));
}

#[test]
fn valid_ok_commits_the_complete_fixed_width_grid() {
    let mut editor = MemoryEditor::new(vec![1, 2, 3], NumericMode::Hexadecimal);
    set_grid_value(&mut editor, 0, "10");
    set_grid_value(&mut editor, 1, "20");
    set_grid_value(&mut editor, 2, "FFFF");

    drop(editor.update(Message::OkPressed));

    assert_eq!(editor.working_words(), &[0x10, 0x20, 0xFFFF]);
    assert_eq!(editor.backing_words(), &[0x10, 0x20, 0xFFFF]);
    assert!(!editor.close_error_pending());
}

#[test]
fn invalid_ok_preserves_memory_and_vetoes_only_one_close_attempt() {
    let mut editor = MemoryEditor::new(vec![1, 2], NumericMode::Decimal);
    set_grid_value(&mut editor, 0, "invalid");

    drop(editor.update(Message::OkPressed));
    drop(editor.update(Message::CloseRequested));

    assert_eq!(editor.working_words(), &[1, 2]);
    assert_eq!(editor.backing_words(), &[1, 2]);
    assert_eq!(editor.last_close_allowed(), Some(false));
    assert!(!editor.close_error_pending());

    drop(editor.update(Message::CloseRequested));
    assert_eq!(editor.last_close_allowed(), Some(true));
}

#[test]
fn alternate_ok_marks_status_one_without_copying_grid_values() {
    let mut editor = MemoryEditor::new(vec![1], NumericMode::Decimal);
    set_grid_value(&mut editor, 0, "9");
    drop(editor.update(Message::AlternateGridModeChanged(true)));
    drop(editor.update(Message::AlternateGridStatusChanged(1)));

    drop(editor.update(Message::OkPressed));

    assert!(editor.alternate_change_marked());
    assert_eq!(editor.working_words(), &[1]);
    assert_eq!(editor.backing_words(), &[1]);
}

#[test]
fn load_uses_the_shared_parser_and_preserves_short_tail() -> io::Result<()> {
    let path = write_test_file("load", "A|B")?;
    let mut editor = MemoryEditor::new(vec![1, 2, 3], NumericMode::Hexadecimal);

    let result = editor.load_selected_file(&path);
    fs::remove_file(&path)?;

    assert!(result.is_ok());
    assert_eq!(editor.working_words(), &[0xA, 0xB, 3]);
    assert_eq!(editor.backing_words(), &[1, 2, 3]);
    assert_eq!(editor.grid_values(), &["A", "B", "3"]);
    assert_eq!(editor.remembered_directory(), path.parent());
    Ok(())
}

#[test]
fn failed_load_keeps_the_old_grid_and_directory_after_partial_writes() -> io::Result<()> {
    let path = write_test_file("bad-load", "A\nnot-hex")?;
    let mut editor = MemoryEditor::new(vec![1, 2], NumericMode::Hexadecimal);
    let old_grid = editor.grid_values().to_vec();

    let error = editor
        .load_selected_file(&path)
        .expect_err("invalid hexadecimal text must fail");
    fs::remove_file(path)?;

    assert!(matches!(
        error,
        HexadecimalTextFileError::HexNumberExpected { line_number: 2 }
    ));
    assert_eq!(editor.working_words(), &[0xA, 2]);
    assert_eq!(editor.grid_values(), old_grid);
    assert_eq!(editor.remembered_directory(), None);
    Ok(())
}

#[test]
fn save_commits_before_a_canceled_dialog() {
    let mut editor = MemoryEditor::new(vec![1, 2], NumericMode::Decimal);
    set_grid_value(&mut editor, 0, "7");

    drop(editor.update(Message::SavePressed));
    drop(editor.update(Message::SaveDialogClosed(None)));

    assert_eq!(editor.working_words(), &[7, 2]);
    assert_eq!(editor.backing_words(), &[7, 2]);
    assert_eq!(editor.remembered_directory(), None);
}

#[test]
fn accepted_save_after_an_invalid_edit_writes_the_prior_buffer() -> io::Result<()> {
    let path = unique_test_path("save");
    let mut editor = MemoryEditor::new(vec![0x12, 0, 0], NumericMode::Hexadecimal);
    set_grid_value(&mut editor, 0, "invalid");

    drop(editor.update(Message::SavePressed));
    editor.save_selected_file(&path)?;
    let saved = fs::read_to_string(&path)?;
    fs::remove_file(&path)?;

    assert_eq!(editor.working_words(), &[0x12, 0, 0]);
    assert_eq!(editor.backing_words(), &[0x12, 0, 0]);
    assert!(editor.close_error_pending());
    assert_eq!(saved, "12 \r\n");
    Ok(())
}

#[test]
fn save_trims_only_trailing_zeros_and_groups_eight_words_per_line() -> io::Result<()> {
    let path = unique_test_path("grouped-save");
    let mut editor =
        MemoryEditor::new(vec![1, 2, 3, 4, 5, 6, 7, 8, 0, 10, 0], NumericMode::Decimal);

    editor.save_selected_file(&path)?;
    let saved = fs::read_to_string(&path)?;
    fs::remove_file(&path)?;

    assert_eq!(saved, "01 02 03 04 05 06 07 08 \r\n00 0A \r\n");
    assert_eq!(editor.remembered_directory(), path.parent());
    Ok(())
}

#[test]
fn update_routes_numeric_modes_invalid_cells_and_file_dialog_launches() {
    let mut editor = MemoryEditor::new(vec![10, 15], NumericMode::Decimal);

    drop(editor.update(Message::GridValueChanged {
        index: 99,
        value: "ignored".to_owned(),
    }));
    drop(editor.update(Message::NumericModeChanged(NumericMode::Binary)));
    assert_eq!(editor.grid_values(), &["1010", "1111"]);
    drop(editor.update(Message::NumericModeChanged(NumericMode::Hexadecimal)));
    assert_eq!(editor.grid_values(), &["A", "F"]);

    drop(editor.update(Message::LoadPressed));
    drop(editor.update(Message::SavePressed));
    drop(editor.update(Message::LoadDialogClosed(None)));
    drop(editor.update(Message::SaveDialogClosed(None)));
}

#[test]
fn dialog_results_cover_success_and_file_errors() -> io::Result<()> {
    let load_path = write_test_file("dialog-load", "A\nB")?;
    let save_path = unique_test_path("dialog-save");
    let mut editor = MemoryEditor::new(vec![1, 2], NumericMode::Hexadecimal);

    drop(editor.update(Message::LoadDialogClosed(Some(load_path.clone()))));
    assert_eq!(editor.working_words(), &[0xA, 0xB]);
    assert_eq!(editor.last_error(), None);

    drop(editor.update(Message::SaveDialogClosed(Some(save_path.clone()))));
    assert!(save_path.exists());
    assert_eq!(editor.last_error(), None);

    drop(editor.update(Message::LoadDialogClosed(Some(
        load_path.with_file_name("missing-load.txt"),
    ))));
    assert!(editor.last_error().is_some());
    drop(editor.update(Message::SaveDialogClosed(Some(
        save_path.join("missing-save.txt"),
    ))));
    assert!(editor.last_error().is_some());

    fs::remove_file(load_path)?;
    fs::remove_file(save_path)?;
    Ok(())
}

fn set_grid_value(editor: &mut MemoryEditor, index: usize, value: &str) {
    drop(editor.update(Message::GridValueChanged {
        index,
        value: value.to_owned(),
    }));
}

fn write_test_file(stem: &str, contents: &str) -> io::Result<PathBuf> {
    let path = unique_test_path(stem);
    fs::write(&path, contents)?;
    Ok(path)
}

fn unique_test_path(stem: &str) -> PathBuf {
    let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
    let folder = Path::new(".temp");
    fs::create_dir_all(folder).expect("test temporary directory must be available");
    folder.join(format!(
        "memory-editor-{stem}-{}-{id}.txt",
        std::process::id()
    ))
}
