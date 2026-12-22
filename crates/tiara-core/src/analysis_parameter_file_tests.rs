use std::error::Error as _;
use std::io::Cursor;
use std::path::PathBuf;

use super::*;

#[derive(Default)]
struct TestStructuredCodec {
    write_status: u32,
    read_result: Option<StructuredReadResult>,
    metadata: Option<StructuredParameterMetadata>,
    read_mode: Option<StructuredReadMode>,
    bound_context_was_loaded: bool,
}

impl StructuredParameterCodec for TestStructuredCodec {
    fn write(
        &mut self,
        _path: &Path,
        metadata: &StructuredParameterMetadata,
        _record: &NativeAnalysisParameterRecord,
    ) -> io::Result<u32> {
        self.metadata = Some(metadata.clone());
        Ok(self.write_status)
    }

    fn read(&mut self, _path: &Path, mode: StructuredReadMode) -> io::Result<StructuredReadResult> {
        self.read_mode = Some(mode);
        self.bound_context_was_loaded = mode == StructuredReadMode::BoundContext;
        self.read_result
            .clone()
            .ok_or_else(|| io::Error::other("missing test result"))
    }
}

#[derive(Default)]
struct Statuses(Vec<u32>);

impl AnalysisParameterStatusRecorder for Statuses {
    fn record_status(&mut self, status: u32) {
        self.0.push(status);
    }
}

struct CommaCodec;

impl AnalysisParameterTextCodec for CommaCodec {
    fn format_float(&self, value: f64) -> String {
        value.to_string().replace('.', ",")
    }

    fn parse_float(&self, token: &str) -> Result<f64, AnalysisParameterFileError> {
        token
            .replace(',', ".")
            .parse()
            .map_err(|_| AnalysisParameterFileError::InvalidFloat(token.to_owned()))
    }
}

#[test]
fn structured_save_supplies_metadata_and_records_only_a_nonzero_status() {
    let mut codec = TestStructuredCodec {
        write_status: 17,
        ..TestStructuredCodec::default()
    };
    let mut statuses = Statuses::default();

    save_analysis_parameter_file(
        "not-opened-by-test.prm",
        AnalysisParameterFormat::Structured,
        "16.0",
        &NativeAnalysisParameterRecord::default(),
        &[],
        &[],
        &mut codec,
        &InvariantAnalysisParameterTextCodec,
        &mut statuses,
    )
    .unwrap_or_else(|error| panic!("structured adapter failed: {error}"));

    let metadata = codec
        .metadata
        .as_ref()
        .unwrap_or_else(|| panic!("metadata missing"));
    assert_eq!(metadata.title, "Analysis parameters");
    assert_eq!(metadata.version, "V1.00");
    assert_eq!(metadata.product, "TINA 16.0");
    assert_eq!(statuses.0, [17]);
}

#[test]
fn text_save_uses_fixed_positions_and_typed_values() {
    let definitions = definitions();
    let mut values = vec![0.0; ANALYSIS_PARAMETER_COUNT];
    values[0] = 12.9;
    values[1] = 1.0;
    values[2] = 1.0;
    values[3] = 2.5;
    let mut output = Vec::new();

    write_analysis_parameter_text(&mut output, &definitions, &values, &CommaCodec)
        .unwrap_or_else(|error| panic!("text write failed: {error}"));
    let text = String::from_utf8(output).unwrap_or_else(|error| panic!("UTF-8: {error}"));
    let lines: Vec<_> = text.lines().collect();

    assert_eq!(lines.len(), ANALYSIS_PARAMETER_COUNT + 1);
    assert_eq!(lines[0], "Parameter Value");
    assert_eq!(lines[1], "P0 13");
    assert_eq!(lines[2], "P1 1");
    assert_eq!(lines[3], "P2 On");
    assert_eq!(lines[4], "P3 2,5");
}

#[test]
fn text_save_keeps_bytes_written_before_an_output_error() {
    struct LimitedWriter {
        bytes: Vec<u8>,
        remaining: usize,
    }
    impl Write for LimitedWriter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::other("output limit reached"));
            }
            let count = self.remaining.min(buffer.len());
            self.bytes.extend_from_slice(&buffer[..count]);
            self.remaining -= count;
            Ok(count)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut output = LimitedWriter {
        bytes: Vec::new(),
        remaining: TEXT_HEADING.len() + 1,
    };
    let values = [0.0; ANALYSIS_PARAMETER_COUNT];

    let error = write_analysis_parameter_text(
        &mut output,
        &definitions(),
        &values,
        &InvariantAnalysisParameterTextCodec,
    )
    .expect_err("the limited writer must fail after the heading");

    assert!(matches!(error, AnalysisParameterFileError::Io(_)));
    assert_eq!(output.bytes, b"Parameter Value\n");
}

#[test]
fn text_load_merges_recognized_values_and_keeps_unspecified_values() {
    let definitions = definitions();
    let mut values = vec![9.0; ANALYSIS_PARAMETER_COUNT];
    let input = Cursor::new("Parameter Value\nP0 -4\nP1 0\nP2 On\nP3 3,25\n");

    import_analysis_parameter_text(input, &definitions, &mut values, &CommaCodec)
        .unwrap_or_else(|error| panic!("text import failed: {error}"));

    assert_eq!(&values[..5], &[-4.0, 0.0, 1.0, 3.25, 9.0]);
}

#[test]
fn text_load_keeps_prior_updates_when_a_later_value_is_invalid() {
    let definitions = definitions();
    let mut values = vec![9.0; ANALYSIS_PARAMETER_COUNT];
    let input = Cursor::new("Parameter Value\nP0 4\nP1 invalid\n");

    let error = import_analysis_parameter_text(input, &definitions, &mut values, &CommaCodec)
        .expect_err("the second value must fail");

    assert!(matches!(
        error,
        AnalysisParameterFileError::InvalidInteger(_)
    ));
    assert_eq!(values[0].to_bits(), 4.0_f64.to_bits());
    assert_eq!(values[1].to_bits(), 9.0_f64.to_bits());
}

#[test]
fn text_load_uses_the_last_definition_with_a_duplicate_position() {
    let mut definitions = definitions();
    definitions[4].line_position = 1;
    let mut values = vec![9.0; ANALYSIS_PARAMETER_COUNT];

    import_analysis_parameter_text(
        Cursor::new("Parameter Value\nignored 22.5\n"),
        &definitions,
        &mut values,
        &InvariantAnalysisParameterTextCodec,
    )
    .unwrap_or_else(|error| panic!("text import failed: {error}"));

    assert_eq!(values[0].to_bits(), 9.0_f64.to_bits());
    assert_eq!(values[4].to_bits(), 22.5_f64.to_bits());
}

#[test]
fn structured_temporary_load_replaces_outputs_before_status_is_recorded() {
    let expected = NativeAnalysisParameterRecord {
        configuration: [0xA5; NATIVE_CONFIGURATION_SIZE],
        comment: "loaded".to_owned(),
    };
    let mut codec = TestStructuredCodec {
        read_result: Some(StructuredReadResult {
            record: Some(expected.clone()),
            status: 23,
        }),
        ..TestStructuredCodec::default()
    };
    let mut output = NativeAnalysisParameterRecord::default();
    let mut statuses = Statuses::default();

    load_analysis_parameter_file(
        "not-opened-by-test.prm",
        AnalysisParameterFormat::Structured,
        NativeAnalysisParameterTarget::Replace(&mut output),
        &[],
        &mut [],
        &mut codec,
        &InvariantAnalysisParameterTextCodec,
        &mut statuses,
    )
    .unwrap_or_else(|error| panic!("structured load failed: {error}"));

    assert_eq!(output, expected);
    assert_eq!(statuses.0, [23]);
}

#[test]
fn structured_bound_context_does_not_require_a_temporary_record() {
    let mut codec = TestStructuredCodec {
        read_result: Some(StructuredReadResult {
            record: None,
            status: 0,
        }),
        ..TestStructuredCodec::default()
    };
    let mut statuses = Statuses::default();

    load_analysis_parameter_file(
        PathBuf::from("not-opened-by-test.prm"),
        AnalysisParameterFormat::Structured,
        NativeAnalysisParameterTarget::BoundContext,
        &[],
        &mut [],
        &mut codec,
        &InvariantAnalysisParameterTextCodec,
        &mut statuses,
    )
    .unwrap_or_else(|error| panic!("structured load failed: {error}"));

    assert!(codec.bound_context_was_loaded);
    assert_eq!(codec.read_mode, Some(StructuredReadMode::BoundContext));
    assert!(statuses.0.is_empty());
}

#[test]
fn file_errors_report_each_contract_and_only_io_has_a_source() {
    let errors = [
        (
            AnalysisParameterFileError::DefinitionCount { actual: 44 },
            "Expected 45 parameter definitions, got 44.",
        ),
        (
            AnalysisParameterFileError::InvalidLinePosition {
                parameter: 2,
                position: 0,
            },
            "Parameter 2 has invalid line position 0.",
        ),
        (
            AnalysisParameterFileError::MissingTemporaryRecord,
            "The structured reader did not return a temporary record.",
        ),
        (
            AnalysisParameterFileError::InvalidInteger("many".to_owned()),
            "Invalid integer value: many",
        ),
        (
            AnalysisParameterFileError::InvalidFloat("wide".to_owned()),
            "Invalid floating-point value: wide",
        ),
        (
            AnalysisParameterFileError::InvalidChoiceIndex {
                parameter: 3,
                index: 7,
            },
            "Parameter 3 has invalid choice index 7.",
        ),
        (
            AnalysisParameterFileError::UnknownChoice {
                parameter: 4,
                value: "Automatic".to_owned(),
            },
            "Parameter 4 has unknown choice: Automatic",
        ),
    ];

    for (error, expected) in errors {
        assert_eq!(error.to_string(), expected);
        assert!(error.source().is_none());
    }

    let io_error = AnalysisParameterFileError::from(io::Error::other("disk error"));
    assert_eq!(io_error.to_string(), "disk error");
    assert!(io_error.source().is_some());
}

fn definitions() -> Vec<AnalysisParameterDefinition> {
    (0..ANALYSIS_PARAMETER_COUNT)
        .map(|index| AnalysisParameterDefinition {
            name: format!("P{index}"),
            line_position: index + 1,
            kind: match index {
                0 => AnalysisParameterKind::Integer,
                1 => AnalysisParameterKind::Boolean,
                2 => AnalysisParameterKind::Choice(vec!["Off".to_owned(), "On".to_owned()]),
                _ => AnalysisParameterKind::FloatingPoint,
            },
        })
        .collect()
}
