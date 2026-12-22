use std::collections::BTreeMap;

use super::*;

#[derive(Debug, Default)]
struct Store {
    files: BTreeMap<PathBuf, Vec<String>>,
    saves: Vec<(PathBuf, Vec<String>)>,
    removed: Vec<PathBuf>,
}

impl SequenceFileStore for Store {
    fn load_lines(&mut self, path: &Path) -> Result<Vec<String>, Error> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| Error::File(String::from("load failed")))
    }

    fn save_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), Error> {
        self.saves.push((path.to_path_buf(), lines.to_vec()));
        Ok(())
    }

    fn remove_if_present(&mut self, path: &Path) {
        self.removed.push(path.to_path_buf());
    }
}

#[derive(Debug)]
struct Parser {
    result: Result<bool, ValidationError>,
    calls: Vec<(PathBuf, ParseMode)>,
}

impl Default for Parser {
    fn default() -> Self {
        Self {
            result: Ok(true),
            calls: Vec::new(),
        }
    }
}

impl SequenceParser for Parser {
    fn validate(&mut self, path: &Path, mode: ParseMode) -> Result<bool, ValidationError> {
        self.calls.push((path.to_path_buf(), mode));
        self.result.clone()
    }
}

fn config() -> TimedSequenceConfig {
    TimedSequenceConfig {
        enabled: true,
        lines: vec![String::from("10, 1"), String::from("20, 2")],
    }
}

#[test]
fn create_starts_with_empty_disabled_data_and_allows_close() {
    let mut window = Window::new();

    assert!(window.staged_lines().is_empty());
    assert!(!window.enabled());
    assert!(window.close_query());
}

#[test]
fn setup_stages_model_without_mutating_it() {
    let model = config();
    let window = Window::from_config(&model);

    assert!(window.enabled());
    assert_eq!(window.staged_lines(), model.lines);
    assert_eq!(model, config());
}

#[test]
fn clear_only_empties_the_staged_sequence() {
    let model = config();
    let mut window = Window::from_config(&model);

    window.clear_staged_lines();

    assert!(window.staged_lines().is_empty());
    assert!(window.enabled());
    assert_eq!(model, config());
}

#[test]
fn load_cancel_is_a_noop_and_success_replaces_only_staged_lines() {
    let model = config();
    let mut window = Window::from_config(&model);
    let mut store = Store::default();
    let path = PathBuf::from("C:/sequence.txt");
    store
        .files
        .insert(path.clone(), vec![String::from("loaded")]);

    assert_eq!(window.load_selected(None, &mut store), Ok(false));
    assert_eq!(window.load_selected(Some(&path), &mut store), Ok(true));
    assert_eq!(window.staged_lines(), [String::from("loaded")]);
    assert_eq!(model, config());
}

#[test]
fn valid_accept_uses_serial_transport_file_then_commits_and_removes_it() {
    let mut model = EncodedTimedSequence::from_config(&config());
    let mut window = Window::from_encoded(&model);
    let mut store = Store::default();
    let mut parser = Parser::default();
    let session = Path::new("C:/session");
    let _ = window.update(Message::EnableChanged(false));
    window.clear_staged_lines();

    assert_eq!(
        window.accept(session, &mut model, &mut store, &mut parser),
        Ok(AcceptOutcome::Committed)
    );

    let transport = session.join("serial.txt");
    assert_eq!(store.saves, [(transport.clone(), Vec::new())]);
    assert_eq!(parser.calls, [(transport.clone(), ParseMode::Validation)]);
    assert_eq!(store.removed, [transport]);
    assert_eq!(model.decode(), TimedSequenceConfig::default());
    assert!(window.close_query());
}

#[test]
fn rejected_validation_preserves_model_and_vetoes_one_close() {
    let mut model = EncodedTimedSequence::from_config(&config());
    let original = model.clone();
    let mut window = Window::from_encoded(&model);
    let mut store = Store::default();
    let mut parser = Parser {
        result: Ok(false),
        ..Parser::default()
    };

    assert_eq!(
        window.accept(Path::new("C:/session"), &mut model, &mut store, &mut parser,),
        Ok(AcceptOutcome::CloseVetoed)
    );
    assert_eq!(model, original);
    assert!(!window.close_query());
    assert!(window.close_query());
}

#[test]
fn parser_exception_preserves_model_and_transport_file() {
    let mut model = EncodedTimedSequence::from_config(&config());
    let original = model.clone();
    let mut window = Window::from_encoded(&model);
    let mut store = Store::default();
    let mut parser = Parser {
        result: Err(ValidationError::Backend(String::from("invalid literal"))),
        ..Parser::default()
    };

    assert!(
        window
            .accept(Path::new("C:/session"), &mut model, &mut store, &mut parser,)
            .is_err()
    );
    assert_eq!(model, original);
    assert!(store.removed.is_empty());
    assert!(matches!(window.error(), Some(Error::Parser(_))));
}

#[test]
fn iced_messages_stage_host_actions_without_a_live_window() {
    let mut window = Window::from_config(&config());
    let path = PathBuf::from("C:/sequence.txt");

    let _ = window.update(Message::LoadPathSelected(Some(path.clone())));
    assert_eq!(
        window.take_pending_action(),
        Some(PendingAction::Load(path))
    );
    let _ = window.update(Message::Accept);
    assert_eq!(window.take_pending_action(), Some(PendingAction::Accept));
    let _ = window.update(Message::Cancel);
    assert_eq!(window.take_pending_action(), Some(PendingAction::Cancel));
}
