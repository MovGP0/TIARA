use tiara_format_asc::{Encoding, Record, decode, encode};

#[test]
fn edits_keep_other_lines_and_the_original_encoding() -> std::io::Result<()> {
    let source = b" Version 4\r\nSYMBOL res -8 12 R90\n  WINDOW 1 4 8 Left 2\r\nSYMATTR Value 1k\nFUTURE \xb5";
    let mut file = decode(source)?;
    assert_eq!(file.encoding, Encoding::Latin1);
    assert_eq!(encode(&file)?, source);
    file.lines[3].record = Record::Attribute {
        key: "Value".into(),
        value: "2k".into(),
    };
    assert_eq!(encode(&file)?, b" Version 4\r\nSYMBOL res -8 12 R90\n  WINDOW 1 4 8 Left 2\r\nSYMATTR Value 2k\nFUTURE \xb5");
    file.lines[3].record = Record::Attribute {
        key: "Value".into(),
        value: "2kΩ".into(),
    };
    assert!(encode(&file).is_err());
    file.encoding = Encoding::Utf16Le;
    let bytes = encode(&file)?;
    assert_eq!(decode(&bytes)?.lines[3].record, file.lines[3].record);
    Ok(())
}

#[test]
fn rejects_partial_records_and_line_injection() -> std::io::Result<()> {
    assert!(decode(b"\xff\xfeV").is_err());
    assert!(decode(b"Version 4\nWIRE 0 0 0").is_err());
    let mut file = decode(b"Version 4\nSYMATTR Value 1k")?;
    file.lines[1].record = Record::Attribute {
        key: "Value".into(),
        value: "2k\nWIRE 0 0 1 1".into(),
    };
    assert!(encode(&file).is_err());
    Ok(())
}

#[test]
fn dotted_version_and_repository_examples_round_trip() -> std::io::Result<()> {
    let source = b"Version 4.1\r\nSHEET 1 880 680\r\n";
    let file = decode(source)?;
    assert_eq!(
        file.lines[0].record,
        Record::Version {
            major: 4,
            minor: Some(1)
        }
    );
    assert_eq!(encode(&file)?, source);
    assert!(decode(b"Version 4.1.0").is_err());
    let folder = std::path::Path::new(env!("TIARA_EXAMPLES")).join("Import/LTSpice");
    let mut count = 0;
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("asc"))
        {
            let bytes = std::fs::read(&path)?;
            let encoded = encode(&decode(&bytes)?)?;
            assert!(encoded == bytes, "Changed {}", path.display());
            count += 1;
        }
    }
    assert!(count > 0);
    Ok(())
}
