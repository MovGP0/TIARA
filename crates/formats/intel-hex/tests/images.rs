use std::{io, path::Path};
use tiara_format_intel_hex::{Document, IntelHex, Record, decode, encode};
use tiara_format_ports::{Export, Import};

#[test]
fn pic_examples_keep_order_and_spelling() -> io::Result<()> {
    for name in [
        "Microcontrollers/Pic/rb0 int.hex",
        "PCB/PIC Calculator/calc.hex",
        "PCB/PIC Calculator/calc_sim.hex",
    ] {
        let text = std::fs::read_to_string(Path::new(env!("TIARA_EXAMPLES")).join(name))?;
        let lines = IntelHex.import(text.as_bytes())?;
        assert!(lines.iter().map(String::as_str).eq(text.lines()));
        let mut output = Vec::new();
        IntelHex.export(&lines, &mut output)?;
        assert_eq!(IntelHex.import(&output)?, lines);
    }
    Ok(())
}

#[test]
fn all_types_have_correct_shapes_and_checksums() -> io::Result<()> {
    let records = [
        Record::ExtendedSegment(0x1234),
        Record::Data {
            offset: 0x10,
            bytes: vec![0xab, 0xcd],
        },
        Record::StartSegment {
            cs: 0x1234,
            ip: 0x5678,
        },
        Record::ExtendedLinear(1),
        Record::StartLinear(0x1234_5678),
        Record::End,
    ];
    let mut bytes = Vec::new();
    encode(&Document::new(records.clone())?, &mut bytes)?;
    assert_eq!(bytes,b":020000021234B6\r\n:02001000ABCD76\r\n:0400000312345678E5\r\n:020000040001F9\r\n:0400000512345678E3\r\n:00000001FF\r\n");
    bytes.make_ascii_lowercase();
    assert!(decode(&bytes)?.records().eq(records.iter()));
    let mut saved = Vec::new();
    IntelHex.export(&IntelHex.import(&bytes)?, &mut saved)?;
    assert_eq!(saved, bytes);
    Ok(())
}

#[test]
fn bad_checksum_size_record_type_and_eof_are_rejected() {
    for invalid in [
        ":00000001FE",
        ":020000040000FA",
        ":00000001FF\n:00000001FF",
        ":00000006FA\n:00000001FF",
        ":0100000400FB\n:00000001FF",
        ":0200000400FA\n:00000001FF",
        ":0000000ZZZ",
    ] {
        assert!(decode(invalid.as_bytes()).is_err());
    }
    assert!(
        Record::Data {
            offset: 0,
            bytes: vec![0; 256]
        }
        .to_line()
        .is_err()
    );
}
