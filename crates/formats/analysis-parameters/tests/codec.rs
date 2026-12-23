use tiara_format_analysis_parameters::{
    AsciiText, ParameterFile, Parameters, configuration_size, decode, decode_payload, encode,
    encode_payload,
};

#[test]
fn preserves_legacy_widths_and_opaque_bytes() -> std::io::Result<()> {
    for revision in 0x10..=0x24 {
        let Some(width) = configuration_size(revision) else {
            continue;
        };
        let parameters = Parameters {
            revision,
            configuration: vec![0x93; width],
            comment: match revision {
                0x24 => "Δ🦀",
                0x22 | 0x23 => "test",
                _ => "",
            }
            .into(),
        };
        let payload = encode_payload(&parameters, &AsciiText)?;
        assert_eq!(decode_payload(revision, &payload, &AsciiText)?, parameters);
        assert!(decode_payload(revision, &payload[1..], &AsciiText).is_err());
        if revision >= 0x22 {
            let file = ParameterFile {
                reserved: [1, 2, 3, 4],
                header: ["Analysis parameters", "V1.00", "date", "", "product", ""]
                    .map(str::to_owned),
                omitted_terminators: [false, false, false, true, false, false],
                parameters,
            };
            let bytes = encode(&file, &AsciiText)?;
            let decoded = decode(&bytes, &AsciiText)?;
            assert_eq!(file, decoded);
            assert_eq!(bytes, encode(&decoded, &AsciiText)?);
        }
    }
    Ok(())
}

#[test]
fn rejects_unrepresentable_comments_and_wrong_prefix_lengths() {
    for (revision, width, comment) in [
        (0x21, 280, "a"),
        (0x22, 280, "Ω"),
        (0x24, 399, ""),
        (0x25, 400, ""),
    ] {
        assert!(
            encode_payload(
                &Parameters {
                    revision,
                    configuration: vec![0; width],
                    comment: comment.into()
                },
                &AsciiText
            )
            .is_err()
        );
    }
}
