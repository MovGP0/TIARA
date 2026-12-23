use super::*;
use crate::pulse_generator::{PulseLevel, PulsePoint};
use std::error::Error as _;
use tiara_format_dgb::DATA_MARKER;

fn definition() -> DsgDefinition {
    DsgDefinition {
        period: 0.5,
        length: 4,
        channels: vec![DsgChannelDefinition::new(
            "D0",
            vec![
                PulsePoint::default(),
                PulsePoint {
                    moment: 1.5,
                    level: PulseLevel::High,
                },
            ],
        )],
    }
}

#[test]
fn definition_writer_emits_typed_channel_records() {
    let mut output = Vec::new();

    write_definition(&mut output, &definition()).expect("write DSG definition");

    let text = String::from_utf8(output).expect("UTF-8 DSG text");
    assert!(text.starts_with("@ Digital Signal Generator file\n\n.# Period\n0.5"));
    assert!(text.contains("D0\nDefault\nLow\n\n1.5\nHigh"));
    assert!(text.ends_with(".# end of psg\n.@ end of file\n"));
    assert!(!text.contains(DATA_MARKER));
}

#[test]
fn definition_reader_updates_recognized_channels_and_skips_unknown_ones() {
    let input = b"@ Digital Signal Generator file\n.# Period\n2\n.# Length\n8\nUnknown\nDefault\nHigh\n.# end of psg\nD0\nDefault\nHighZ\n3\nDontcare\n.# end of psg\n.@ end of file\n";
    let mut actual = definition();

    read_definition_into(input.as_slice(), &mut actual).expect("read DSG definition");

    assert!((actual.period - 2.0).abs() < f64::EPSILON);
    assert_eq!(actual.length, 8);
    assert_eq!(actual.channels[0].points.len(), 2);
    assert_eq!(
        actual.channels[0].points[0].level,
        PulseLevel::HighImpedance
    );
    assert_eq!(actual.channels[0].points[1].level, PulseLevel::DontCare);
}

#[test]
fn definition_reader_keeps_a_valid_prefix_after_a_later_error() {
    let input = b"@ Digital Signal Generator file\n.# Period\n3\nD0\nDefault\nHigh\n1\ninvalid\n";
    let mut actual = definition();

    let error =
        read_definition_into(input.as_slice(), &mut actual).expect_err("invalid channel level");

    assert!(matches!(error, DsgReadError::InvalidLevel(_)));
    assert!((actual.period - 3.0).abs() < f64::EPSILON);
    assert_eq!(
        actual.channels[0].points,
        [PulsePoint {
            moment: 0.0,
            level: PulseLevel::High
        }]
    );
}

#[test]
fn read_errors_report_each_failure_and_only_io_has_a_source() {
    let errors = [
        (
            DsgReadError::InvalidHeader("bad".to_owned()),
            "invalid DSG header: bad",
        ),
        (
            DsgReadError::UnexpectedEnd("the marker"),
            "the DSG file ended before the marker",
        ),
        (
            DsgReadError::MissingDefault("D0".to_owned()),
            "channel D0 has no Default marker",
        ),
        (
            DsgReadError::InvalidPeriod("slow".to_owned()),
            "invalid DSG period: slow",
        ),
        (
            DsgReadError::InvalidLength("long".to_owned()),
            "invalid DSG length: long",
        ),
        (
            DsgReadError::InvalidMoment("later".to_owned()),
            "invalid DSG moment: later",
        ),
        (
            DsgReadError::InvalidLevel("middle".to_owned()),
            "invalid DSG level: middle",
        ),
    ];

    for (error, expected) in errors {
        assert_eq!(error.to_string(), expected);
        assert!(error.source().is_none());
    }

    let io_error = DsgReadError::from(io::Error::other("disk error"));
    assert_eq!(io_error.to_string(), "cannot read the DSG file: disk error");
    assert!(io_error.source().is_some());
}

#[test]
fn definition_reader_reports_invalid_header_and_missing_final_marker() {
    let mut invalid_header = definition();
    let error = read_definition_into(b"bad header".as_slice(), &mut invalid_header)
        .expect_err("invalid header");
    assert!(matches!(error, DsgReadError::InvalidHeader(_)));

    let mut missing_marker = definition();
    let error = read_definition_into(
        b"@ Digital Signal Generator file\n".as_slice(),
        &mut missing_marker,
    )
    .expect_err("missing final marker");
    assert!(matches!(
        error,
        DsgReadError::UnexpectedEnd("the final marker")
    ));
}

struct SampleModel {
    length: u32,
    period: f64,
    words: Vec<u32>,
}

impl SampleExportModel for SampleModel {
    fn length(&self) -> u32 {
        self.length
    }

    fn set_length(&mut self, length: u32) {
        self.length = length.min(2);
    }

    fn period(&self) -> f64 {
        self.period
    }

    fn set_period(&mut self, period: f64) {
        self.period = period;
    }

    fn packed_words(&self) -> Vec<u32> {
        self.words.clone()
    }
}

#[test]
fn sample_writer_uses_temporary_length_and_restores_on_success() {
    let mut model = SampleModel {
        length: 4,
        period: 0.5,
        words: vec![0b00_01, 0b11_10],
    };
    let mut output = Vec::new();

    write_sample_data(&mut output, &mut model).expect("write DSG samples");

    let text = String::from_utf8(output).expect("UTF-8 DGB text");
    assert!(text.contains(".# Period\n1\n.# Length\n2"));
    assert!(text.contains(".# Data\n0000000000000001\n0000000000000011"));
    assert_eq!(model.length, 2);
    assert!((model.period - 0.5).abs() < f64::EPSILON);
}
