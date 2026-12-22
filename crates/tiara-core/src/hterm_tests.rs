use std::path::{Path, PathBuf};

use super::*;

#[derive(Debug, Default)]
struct RuntimeStore {
    saves: Vec<(PathBuf, Vec<String>)>,
    removed: Vec<PathBuf>,
}

impl RuntimeFileStore for RuntimeStore {
    fn save_lines(&mut self, path: &Path, lines: &[String]) -> Result<(), RuntimeError> {
        self.saves.push((path.to_path_buf(), lines.to_vec()));
        Ok(())
    }

    fn remove_if_present(&mut self, path: &Path) {
        self.removed.push(path.to_path_buf());
    }
}

#[derive(Debug, Default)]
struct RuntimeParser {
    calls: Vec<(u64, PathBuf, ParseMode)>,
}

impl RuntimeBackend for RuntimeParser {
    fn parse_data_file(
        &mut self,
        handle: u64,
        path: &Path,
        mode: ParseMode,
    ) -> Result<(), RuntimeError> {
        self.calls.push((handle, path.to_path_buf(), mode));
        Ok(())
    }
}

#[derive(Debug)]
struct ValidationParser {
    next_session: Result<u64, String>,
    result: Result<ValidationOutcome, String>,
    create_paths: Vec<PathBuf>,
    parse_calls: Vec<(u64, PathBuf, ParseMode)>,
    releases: Vec<(u64, PathBuf)>,
}

impl Default for ValidationParser {
    fn default() -> Self {
        Self {
            next_session: Ok(77),
            result: Ok(ValidationOutcome::Accepted),
            create_paths: Vec::new(),
            parse_calls: Vec::new(),
            releases: Vec::new(),
        }
    }
}

impl ValidationBackend for ValidationParser {
    fn create_session(&mut self, working_directory: &Path) -> Result<u64, String> {
        self.create_paths.push(working_directory.to_path_buf());
        self.next_session.clone()
    }

    fn parse_file(
        &mut self,
        session: u64,
        path: &Path,
        mode: ParseMode,
    ) -> Result<ValidationOutcome, String> {
        self.parse_calls.push((session, path.to_path_buf(), mode));
        self.result.clone()
    }

    fn release_session(&mut self, session: u64, working_directory: &Path) {
        self.releases
            .push((session, working_directory.to_path_buf()));
    }
}

#[test]
fn timed_sequence_decodes_flag_and_lines_and_round_trips() {
    let encoded = vec![
        String::from("1"),
        String::from("100, 0x55"),
        String::from("200, 0xaa"),
    ];

    let decoded = TimedSequenceConfig::decode(&encoded);

    assert!(decoded.enabled);
    assert_eq!(decoded.lines, &encoded[1..]);
    assert_eq!(decoded.encode(), encoded);
}

#[test]
fn missing_or_non_one_flag_is_disabled() {
    assert_eq!(
        TimedSequenceConfig::decode(&[]),
        TimedSequenceConfig::default()
    );
    assert!(!TimedSequenceConfig::decode(&[String::from("0")]).enabled);
    assert!(!TimedSequenceConfig::decode(&[String::from("invalid")]).enabled);
}

#[test]
fn payload_adds_carriage_return_then_line_feed_and_nul() {
    assert_eq!(
        prepare_nul_terminated_payload(
            b"AT".to_vec(),
            LineEndings {
                carriage_return: true,
                line_feed: true,
            },
        ),
        b"AT\r\n\0"
    );
}

#[test]
fn empty_payload_is_still_nul_terminated() {
    assert_eq!(
        prepare_nul_terminated_payload(Vec::new(), LineEndings::default()),
        [0]
    );
}

#[test]
fn encoded_decoder_does_not_mutate_source_and_requires_numeric_one() {
    let encoded = EncodedTimedSequence::new(vec![String::from("2"), String::from("100, 0x55")]);
    let original = encoded.clone();

    let decoded = encoded.decode();

    assert!(!decoded.enabled);
    assert_eq!(decoded.lines, [String::from("100, 0x55")]);
    assert_eq!(encoded, original);
}

#[test]
fn edited_lines_replace_encoded_collection_and_insert_flag_zero() {
    let mut encoded = EncodedTimedSequence::new(vec![String::from("old")]);

    encoded.replace_from_lines(&[String::from("10, 1"), String::from("20, 2")], true);

    assert_eq!(encoded.items(), ["1", "10, 1", "20, 2"]);
}

#[test]
fn serialized_text_replaces_encoded_collection_without_validation() {
    let mut encoded = EncodedTimedSequence::new(vec![String::from("old")]);

    encoded.replace_from_text("first\r\nsecond\n", false);

    assert_eq!(encoded.items(), ["0", "first", "second"]);
}

#[test]
fn disabled_runtime_sequence_skips_file_and_backend() {
    let encoded = EncodedTimedSequence::new(vec![String::from("0"), String::from("retained data")]);
    let mut store = RuntimeStore::default();
    let mut parser = RuntimeParser::default();

    assert_eq!(
        apply_runtime_sequence(
            &encoded,
            7,
            Path::new("C:/session"),
            &mut store,
            &mut parser,
        ),
        Ok(RuntimeApplyOutcome::Disabled)
    );
    assert!(store.saves.is_empty());
    assert!(store.removed.is_empty());
    assert!(parser.calls.is_empty());
}

#[test]
fn enabled_runtime_sequence_uses_mode_zero_and_removes_transport_file() {
    let encoded = EncodedTimedSequence::new(vec![String::from("1"), String::from("10, 1")]);
    let mut store = RuntimeStore::default();
    let mut parser = RuntimeParser::default();
    let working_directory = Path::new("C:/session");

    assert_eq!(
        apply_runtime_sequence(&encoded, 19, working_directory, &mut store, &mut parser,),
        Ok(RuntimeApplyOutcome::Applied)
    );

    let path = working_directory.join("serial.txt");
    assert_eq!(store.saves, [(path.clone(), vec![String::from("10, 1")])]);
    assert_eq!(parser.calls, [(19, path.clone(), ParseMode::Runtime)]);
    assert_eq!(store.removed, [path]);
}

#[test]
fn validation_accepts_in_requested_mode_and_releases_session() {
    let mut backend = ValidationParser::default();
    let working_directory = Path::new("C:/session");
    let file = working_directory.join("serial.txt");

    assert_eq!(
        validate_timed_sequence_file(
            &file,
            working_directory,
            ParseMode::Validation,
            &mut backend,
        ),
        Ok(true)
    );
    assert_eq!(backend.create_paths, [working_directory]);
    assert_eq!(backend.parse_calls, [(77, file, ParseMode::Validation)]);
    assert_eq!(backend.releases, [(77, working_directory.to_path_buf())]);
}

#[test]
fn validation_maps_reason_and_location_and_releases_session() {
    let mut backend = ValidationParser {
        result: Ok(ValidationOutcome::Rejected(ParseDiagnostic {
            code: 5,
            location: 23,
        })),
        ..ValidationParser::default()
    };
    let working_directory = Path::new("C:/session");

    let error = validate_timed_sequence_file(
        &working_directory.join("serial.txt"),
        working_directory,
        ParseMode::Validation,
        &mut backend,
    );

    assert_eq!(
        error,
        Err(ValidationError::Parse(TimedSequenceParseError {
            code: 5,
            location: 23,
            reason: ParseErrorReason::OnlyEightBitValuesAccepted,
        }))
    );
    assert_eq!(
        error.as_ref().err().map(ToString::to_string),
        Some(String::from("only 8bit values accepted at location 23"))
    );
    assert_eq!(backend.releases, [(77, working_directory.to_path_buf())]);
}

#[test]
fn every_recovered_parser_error_code_keeps_reason_text() {
    let expected = [
        (1, "invalid literal"),
        (2, "comma expected"),
        (3, "too many data"),
        (4, "invalid list"),
        (5, "only 8bit values accepted"),
        (6, "invalid time value"),
    ];

    for (code, text) in expected {
        assert_eq!(ParseErrorReason::from_code(code).to_string(), text);
    }
}
