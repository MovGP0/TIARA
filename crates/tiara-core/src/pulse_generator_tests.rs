use super::*;

#[test]
fn every_psg_read_error_has_specific_text() {
    let cases = [
        (
            PsgReadError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "gone")),
            "cannot read the PSG file: gone",
        ),
        (
            PsgReadError::UnexpectedEnd("a pulse level"),
            "the PSG file ended before a pulse level",
        ),
        (
            PsgReadError::MissingDefault,
            "the PSG file has no Default section",
        ),
        (
            PsgReadError::InvalidMoment("soon".to_owned()),
            "invalid pulse moment: soon",
        ),
        (
            PsgReadError::InvalidLevel("middle".to_owned()),
            "invalid pulse level: middle",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn writer_emits_the_recovered_structure_without_repeat_data() {
    let mut sequence = PulseSequence::default();
    sequence.points_mut()[0].level = PulseLevel::High;
    sequence.push(PulsePoint {
        moment: 1.5,
        level: PulseLevel::HighImpedance,
    });
    sequence.set_repeat_from(1);
    let mut output = Vec::new();

    write_psg(&mut output, &sequence).expect("write PSG text");

    assert_eq!(
        String::from_utf8(output).expect("UTF-8 PSG text"),
        "@ Pulse generator file\n\nDefault\nHigh\n\n1.5\nHighZ\n\n.@ end of file\n"
    );
}

#[test]
fn psg_lines_keep_level_tokens_and_accept_legacy_and_unicode_micro_signs() {
    for bytes in [
        b"\r\nheader\r\n\r\nDefault\r\nHighZ\r\n12\xb5\r\nDontcare\r\n.@ end".as_slice(),
        "header\nDefault\nHighZ\n\n12µ\nDontcare\n.@\nignored".as_bytes(),
    ] {
        let mut sequence = PulseSequence::empty();
        read_psg(bytes, &mut sequence).unwrap();
        assert_eq!(sequence.points()[0].level, PulseLevel::HighImpedance);
        assert_eq!(sequence.points()[1].level, PulseLevel::DontCare);
        assert_eq!(
            sequence.points()[1].moment.to_bits(),
            (12.0_f64 * 1e-6).to_bits()
        );
    }
    let mut sequence = PulseSequence::empty();
    for bad in [" Low", "High ", "   "] {
        let data = format!("header\nDefault\n{bad}\n.@");
        assert!(matches!(read_psg(data.as_bytes(), &mut sequence),
            Err(PsgReadError::InvalidLevel(level)) if level == bad));
    }
    assert!(sequence.points().is_empty());
}

#[test]
fn psg_reader_distinguishes_each_missing_field_and_keeps_complete_points() {
    for (input, missing, count) in [
        ("\r\n", "the header", 0),
        ("header\n\n", "the Default section", 0),
        ("header\nDefault", "the default level", 0),
        ("header\nDefault\nLow\n100u\n", "a pulse level", 1),
        ("header\nDefault\nHighZ\n0\nHigh\n", "the end marker", 2),
    ] {
        let mut sequence = PulseSequence::empty();
        let error = read_psg(input.as_bytes(), &mut sequence).unwrap_err();
        assert!(matches!(error,PsgReadError::UnexpectedEnd(field) if field == missing));
        assert_eq!(sequence.points().len(), count);
    }
    let mut lines = [Ok(String::new()), Err(io::Error::other("read failed"))].into_iter();
    assert_eq!(
        next_non_empty(&mut lines).unwrap_err().to_string(),
        "read failed"
    );
}

#[test]
fn psg_writer_uses_engineering_times_without_merging_nearby_edges() {
    let mut sequence = PulseSequence::default();
    for (moment, level) in [
        (0.00025, PulseLevel::High),
        (0.000_250_000_001, PulseLevel::DontCare),
        (0.0015, PulseLevel::HighImpedance),
    ] {
        sequence.push(PulsePoint { moment, level });
    }
    let mut data = Vec::new();
    write_psg(&mut data, &sequence).unwrap();
    assert_eq!(
        std::str::from_utf8(&data).unwrap(),
        "@ Pulse generator file\n\nDefault\nLow\n\n250u\nHigh\n\n0.000250000001\nDontcare\n\n1.5m\nHighZ\n\n.@ end of file\n"
    );
    let mut reopened = PulseSequence::empty();
    read_psg(data.as_slice(), &mut reopened).unwrap();
    assert_eq!(reopened, sequence);
}

#[test]
fn parser_reads_blank_separated_points_and_all_levels() {
    let input = b"ignored header\n\nDefault\nLow\n1\nHigh\n2\nDontcare\n3\nHighZ\n.@ end of file\n";
    let mut sequence = PulseSequence::empty();

    read_psg(input.as_slice(), &mut sequence).expect("valid PSG text");

    assert_eq!(
        sequence.points(),
        &[
            PulsePoint::default(),
            PulsePoint {
                moment: 1.0,
                level: PulseLevel::High,
            },
            PulsePoint {
                moment: 2.0,
                level: PulseLevel::DontCare,
            },
            PulsePoint {
                moment: 3.0,
                level: PulseLevel::HighImpedance,
            },
        ]
    );
}

#[test]
fn psg_times_accept_engineering_prefixes_and_keep_the_valid_prefix_on_error() {
    let input = "header\nDefault\nLow\n2n\nHigh\n250µ\nLow\n1.25m\nHigh\n1e-2\nLow\nbad\nHigh\n.@";
    let mut sequence = PulseSequence::empty();
    let error = read_psg(input.as_bytes(), &mut sequence).unwrap_err();
    assert!(matches!(error, PsgReadError::InvalidMoment(text) if text == "bad"));
    let moments: Vec<_> = sequence.points().iter().map(|point| point.moment).collect();
    assert_eq!(moments, [0.0, 2e-9, 250e-6, 1.25e-3, 0.01]);
}

#[test]
fn parser_requires_the_default_marker() {
    let mut sequence = PulseSequence::empty();

    let error = read_psg(b"header\nNot default\n".as_slice(), &mut sequence)
        .expect_err("missing Default marker");

    assert!(matches!(error, PsgReadError::MissingDefault));
    assert!(sequence.points().is_empty());
}

#[test]
fn parser_keeps_the_valid_prefix_after_a_later_level_error() {
    let mut sequence = PulseSequence::empty();

    let error = read_psg(
        b"header\nDefault\nHigh\n1.25\ninvalid\n".as_slice(),
        &mut sequence,
    )
    .expect_err("invalid second level");

    assert!(matches!(error, PsgReadError::InvalidLevel(_)));
    assert_eq!(
        sequence.points(),
        &[PulsePoint {
            moment: 0.0,
            level: PulseLevel::High,
        }]
    );
}

#[test]
fn parser_and_writer_round_trip_the_sequence() {
    let mut expected = PulseSequence::default();
    expected.push(PulsePoint {
        moment: 2.75,
        level: PulseLevel::DontCare,
    });
    let mut text = Vec::new();
    write_psg(&mut text, &expected).expect("write PSG text");
    let mut actual = PulseSequence::empty();

    read_psg(text.as_slice(), &mut actual).expect("read PSG text");

    assert_eq!(actual, expected);
}
