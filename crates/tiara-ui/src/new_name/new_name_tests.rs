use super::*;
use std::cell::RefCell;

#[derive(Debug)]
struct FakeFileProbe {
    result: bool,
    paths: RefCell<Vec<PathBuf>>,
}

impl FileProbe for FakeFileProbe {
    fn is_existing_file(&self, path: &Path) -> bool {
        self.paths.borrow_mut().push(path.to_owned());
        self.result
    }
}

fn probe(result: bool) -> FakeFileProbe {
    FakeFileProbe {
        result,
        paths: RefCell::new(Vec::new()),
    }
}

#[test]
fn letter_predicate_accepts_only_ascii_letters_and_allowed_underscore() {
    assert!(is_ascii_letter(u16::from(b'A'), false));
    assert!(is_ascii_letter(u16::from(b'Z'), false));
    assert!(is_ascii_letter(u16::from(b'a'), false));
    assert!(is_ascii_letter(u16::from(b'z'), false));
    assert!(!is_ascii_letter(u16::from(b'_'), false));
    assert!(is_ascii_letter(u16::from(b'_'), true));
    assert!(!is_ascii_letter(u16::from(b'0'), true));
    assert!(!is_ascii_letter(0x00e9, true));
}

#[test]
fn digit_predicate_accepts_only_ascii_decimal_digits() {
    assert!(is_ascii_digit(u16::from(b'0')));
    assert!(is_ascii_digit(u16::from(b'9')));
    assert!(!is_ascii_digit(u16::from(b'/')));
    assert!(!is_ascii_digit(u16::from(b':')));
    assert!(!is_ascii_digit(0xff11));
}

#[test]
fn identifier_validation_uses_first_and_later_character_rules() {
    assert!(is_valid_identifier("Name"));
    assert!(is_valid_identifier("_name2"));
    assert!(!is_valid_identifier(""));
    assert!(!is_valid_identifier("2name"));
    assert!(!is_valid_identifier("new name"));
    assert!(!is_valid_identifier("naïve"));
    assert!(!is_valid_identifier("😀"));
}

#[test]
fn invalid_attempt_stores_text_shows_message_and_allows_retry() {
    let mut window = Window::new(
        "Initial",
        "Invalid project name",
        ValidationMode::Identifier,
    );
    let _ = window.update(Message::NameChanged("2invalid".into()));

    assert_eq!(
        window.attempt_accept(&probe(false)),
        CloseDecision::KeepOpen
    );
    assert_eq!(window.stored_result(), "2invalid");
    assert_eq!(window.shown_message(), Some("Invalid project name"));
    assert!(!window.validation_failed());
    assert!(!window.is_accepted());

    let _ = window.update(Message::NameChanged("Valid_2".into()));
    assert_eq!(window.attempt_accept(&probe(false)), CloseDecision::Allow);
    assert_eq!(window.stored_result(), "Valid_2");
    assert_eq!(window.shown_message(), None);
    assert!(window.is_accepted());
}

#[test]
fn empty_error_message_still_blocks_invalid_close() {
    let mut window = Window::new("", "", ValidationMode::Identifier);

    assert_eq!(
        window.attempt_accept(&probe(false)),
        CloseDecision::KeepOpen
    );
    assert_eq!(window.shown_message(), None);
    assert_eq!(window.stored_result(), "");
}

#[test]
fn file_mode_probes_exact_backslash_concatenation() {
    let file_probe = probe(true);
    let mut window = Window::new(
        r"C:\projects\demo",
        "Missing file",
        ValidationMode::ExistingFile {
            configured_tail: "manifest.tcl".into(),
        },
    );

    assert_eq!(window.attempt_accept(&file_probe), CloseDecision::Allow);
    assert_eq!(
        file_probe.paths.borrow().as_slice(),
        [PathBuf::from(r"C:\projects\demo\manifest.tcl")]
    );
}

#[test]
fn file_mode_rejects_probe_failure_without_empty_input_special_case() {
    let file_probe = probe(false);
    let mut window = Window::new(
        "",
        "Missing file",
        ValidationMode::ExistingFile {
            configured_tail: "tail.dat".into(),
        },
    );

    assert_eq!(window.attempt_accept(&file_probe), CloseDecision::KeepOpen);
    assert_eq!(
        file_probe.paths.borrow().as_slice(),
        [PathBuf::from(r"\tail.dat")]
    );
    assert_eq!(window.stored_result(), "");
}

#[test]
fn update_exposes_validation_and_cancel_actions() {
    let mut window = Window::new("Name", "", ValidationMode::Identifier);
    let _ = window.update(Message::Accept);
    assert_eq!(window.take_action(), Some(Action::Validate));
    let _ = window.update(Message::Cancel);
    assert_eq!(window.take_action(), Some(Action::CloseCancelled));
}
