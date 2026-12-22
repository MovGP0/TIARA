use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::{
    DEFAULT_EXTENSION, DefaultLoadOutcome, DeviceReference, FILE_FILTER, FileSelectError, Message,
    ModalResult, PendingAction, PmBusDataRecord, PmBusParseFlags, PmBusParser, TextFileStore,
    Window,
};

#[test]
fn update_routes_each_file_selection_message() {
    let mut window = Window::default();
    drop(window.update(Message::FileTextChanged("typed".to_owned())));
    drop(window.update(Message::OpenPathSelected(None)));
    drop(window.update(Message::SavePathSelected(Some(PathBuf::from("saved.txt")))));
    assert_eq!(
        window.take_pending_action(),
        Some(PendingAction::SavePreview(PathBuf::from("saved.txt")))
    );
    drop(window.update(Message::SavePathSelected(None)));
    drop(window.update(Message::LoadDefault));
    assert_eq!(
        window.take_pending_action(),
        Some(PendingAction::LoadDefault)
    );
    drop(window.update(Message::ClearStatus));
    drop(window.update(Message::Open));
    drop(window.update(Message::SaveAs));
}

#[derive(Debug, Default)]
struct FileStore {
    files: BTreeMap<PathBuf, String>,
    available: BTreeSet<PathBuf>,
    saves: Vec<(PathBuf, String)>,
}

impl TextFileStore for FileStore {
    fn is_available(&self, path: &Path) -> bool {
        self.available.contains(path)
    }

    fn load_text(&mut self, path: &Path) -> Result<String, FileSelectError> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| FileSelectError::File(String::from("load failed")))
    }

    fn save_text(&mut self, path: &Path, text: &str) -> Result<(), FileSelectError> {
        self.saves.push((path.to_path_buf(), text.to_owned()));
        Ok(())
    }
}

#[derive(Debug, Default)]
struct Parser {
    paths: Vec<PathBuf>,
    failure: bool,
}

impl PmBusParser for Parser {
    fn parse(
        &mut self,
        working_file: &Path,
        flags: &mut PmBusParseFlags,
    ) -> Result<(), FileSelectError> {
        self.paths.push(working_file.to_path_buf());
        if self.failure {
            return Err(FileSelectError::Parser(String::from("invalid PMBus data")));
        }
        flags.first = 4;
        flags.second = 9;
        Ok(())
    }
}

fn window() -> Window {
    Window::new(
        PathBuf::from("C:/circuits/design.tsc"),
        PathBuf::from("C:/TINA"),
    )
}

#[test]
fn create_resets_transaction_fields_and_assigns_both_filters() {
    let mut window = window();
    window.accepted_output_path = String::from("old");
    window.parser_flags = PmBusParseFlags {
        first: 4,
        second: 9,
    };
    window.set_device_reference(Some(DeviceReference {
        default_file_prefix: String::from("IR3806"),
    }));
    window.set_pmbus_record(Some(PmBusDataRecord::default()));

    window.form_create();

    assert!(window.form_close_query());
    assert!(window.accepted_output_path().is_empty());
    assert_eq!(window.parser_flags(), PmBusParseFlags::default());
    assert!(window.device_reference.is_none());
    assert!(window.pmbus_record().is_none());
    assert_eq!(
        window.dialog_settings(),
        (FILE_FILTER, FILE_FILTER, DEFAULT_EXTENSION)
    );
}

#[test]
fn cancel_sets_close_permission_without_rolling_back_staged_state() {
    let mut window = window();
    window.close_permitted = false;
    window.file_text = String::from("staged.dat");
    window.memo_text = String::from("staged preview");

    let _ = window.update(Message::Cancel);

    assert_eq!(window.modal_result(), ModalResult::Cancel);
    assert!(window.form_close_query());
    assert_eq!(window.file_text(), "staged.dat");
    assert_eq!(window.memo_text(), "staged preview");
}

#[test]
fn open_cancel_is_a_noop_and_accepted_open_replaces_preview() {
    let mut window = window();
    window.file_text = String::from("old.dat");
    window.memo_text = String::from("old");
    let mut store = FileStore::default();
    let selected = PathBuf::from("C:/data/new.dat");
    store
        .files
        .insert(selected.clone(), String::from("new preview"));

    assert_eq!(window.select_file(None, &mut store), Ok(false));
    assert!(window.select_file(Some(&selected), &mut store).is_ok());

    assert_eq!(window.file_text(), selected.to_string_lossy());
    assert_eq!(window.memo_text(), "new preview");
    assert!(window.accepted_output_path().is_empty());
}

#[test]
fn save_preview_does_not_change_selection_or_acceptance() {
    let mut window = window();
    window.file_text = String::from("source.dat");
    window.memo_text = String::from("preview");
    let mut store = FileStore::default();
    let destination = PathBuf::from("C:/exports/copy.txt");

    assert_eq!(window.save_preview_as(None, &mut store), Ok(false));
    assert_eq!(
        window.save_preview_as(Some(&destination), &mut store),
        Ok(true)
    );

    assert_eq!(store.saves, [(destination, String::from("preview"))]);
    assert_eq!(window.file_text(), "source.dat");
    assert!(window.accepted_output_path().is_empty());
}

#[test]
fn ok_validates_the_working_copy_before_publishing_exact_edit_text() {
    let mut window = window();
    window.file_text = String::from("relative/device.xsf");
    window.memo_text = String::from("PMBUS CONTENT");
    let mut store = FileStore::default();
    let mut parser = Parser::default();
    let session = PathBuf::from("C:/session");

    assert_eq!(window.ok_click(&session, &mut store, &mut parser), Ok(true));

    let working = PathBuf::from("C:/session/pmbus.xsf");
    assert_eq!(
        store.saves,
        [(working.clone(), String::from("PMBUS CONTENT"))]
    );
    assert_eq!(parser.paths, [working]);
    assert_eq!(
        window.parser_flags(),
        PmBusParseFlags {
            first: 4,
            second: 9
        }
    );
    assert_eq!(window.accepted_output_path(), "relative/device.xsf");
}

#[test]
fn empty_or_invalid_ok_does_not_publish_a_new_path() {
    let mut window = window();
    let mut store = FileStore::default();
    let mut parser = Parser::default();
    assert_eq!(
        window.ok_click(Path::new("C:/session"), &mut store, &mut parser),
        Ok(false)
    );

    window.file_text = String::from("bad.dat");
    window.memo_text = String::from("bad");
    parser.failure = true;
    assert!(
        window
            .ok_click(Path::new("C:/session"), &mut store, &mut parser)
            .is_err()
    );

    assert!(window.accepted_output_path().is_empty());
    assert_eq!(window.parser_flags().first, 1);
}

#[test]
fn default_load_prefers_the_circuit_file_and_remains_staged() {
    let mut window = window();
    window.set_device_reference(Some(DeviceReference {
        default_file_prefix: String::from("IR3806"),
    }));
    let circuit_default = PathBuf::from("C:/circuits").join("IR3806_default_data_file.txt");
    let library_default = PathBuf::from("C:/TINA")
        .join("SpiceLib")
        .join("IR3806_default_data_file.txt");
    let mut store = FileStore::default();
    store
        .available
        .extend([circuit_default.clone(), library_default]);
    store
        .files
        .insert(circuit_default.clone(), String::from("circuit default"));

    let outcome = window.load_default(&mut store);

    assert_eq!(
        outcome,
        Ok(DefaultLoadOutcome::Staged(circuit_default.clone()))
    );
    assert_eq!(window.file_text(), circuit_default.to_string_lossy());
    assert_eq!(window.memo_text(), "circuit default");
    assert!(window.accepted_output_path().is_empty());
}

#[test]
fn missing_default_clears_present_record_and_cancel_does_not_restore_it() {
    let mut window = window();
    window.set_device_reference(Some(DeviceReference {
        default_file_prefix: String::from("TPS546D24"),
    }));
    window.set_pmbus_record(Some(PmBusDataRecord {
        name: String::from("configured"),
        selected_path: String::from("missing.txt"),
        source_available: true,
        flags: PmBusParseFlags {
            first: 3,
            second: 7,
        },
        payload: vec![1, 2, 3],
    }));
    window.file_text = String::from("old.dat");
    window.memo_text = String::from("old preview");
    let mut store = FileStore::default();

    let outcome = window
        .load_default(&mut store)
        .expect("missing path outcome");
    let _ = window.update(Message::Cancel);

    assert!(matches!(outcome, DefaultLoadOutcome::RecordCleared(_)));
    assert_eq!(window.pmbus_record(), Some(&PmBusDataRecord::default()));
    assert!(window.file_text().is_empty());
    assert!(window.memo_text().is_empty());
    assert!(window.status().is_some());
}

#[test]
fn missing_default_without_a_record_preserves_staged_controls() {
    let mut window = window();
    window.file_text = String::from("old.dat");
    window.memo_text = String::from("old preview");
    let mut store = FileStore::default();

    let outcome = window.load_default(&mut store);

    assert_eq!(outcome, Ok(DefaultLoadOutcome::Unchanged));
    assert_eq!(window.file_text(), "old.dat");
    assert_eq!(window.memo_text(), "old preview");
    assert_eq!(window.status(), None);
}

#[test]
fn iced_messages_stage_host_actions_without_a_live_window() {
    let mut window = window();
    let selected = PathBuf::from("C:/data/device.mic");
    let _ = window.update(Message::OpenPathSelected(Some(selected.clone())));
    assert_eq!(
        window.take_pending_action(),
        Some(PendingAction::LoadSelected(selected))
    );

    let _ = window.update(Message::Accept);
    assert_eq!(window.modal_result(), ModalResult::Ok);
    assert_eq!(window.take_pending_action(), Some(PendingAction::Validate));
}

#[test]
fn show_clears_preview_and_leaves_path_when_no_source_is_available() {
    let mut window = window();
    window.file_text = "existing.dat".to_owned();
    window.memo_text = "stale preview".to_owned();
    window.set_pmbus_record(Some(PmBusDataRecord {
        selected_path: "ignored.dat".to_owned(),
        payload: b"ignored".to_vec(),
        ..PmBusDataRecord::default()
    }));

    assert_eq!(window.form_show(), Ok(false));
    assert_eq!(window.file_text(), "existing.dat");
    assert!(window.memo_text().is_empty());
}

#[test]
fn show_loads_source_zero_preview_and_path_when_available() {
    let mut window = window();
    window.set_pmbus_record(Some(PmBusDataRecord {
        selected_path: "device/source.txt".to_owned(),
        source_available: true,
        payload: b"line one\nline two".to_vec(),
        ..PmBusDataRecord::default()
    }));

    assert_eq!(window.form_show(), Ok(true));
    assert_eq!(window.file_text(), "device/source.txt");
    assert_eq!(window.memo_text(), "line one\nline two");
}
