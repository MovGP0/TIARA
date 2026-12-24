use std::io;
use tiara_format_altium_schematic::{
    Altium, Component, Direction, Label, Pin, Point, SchDoc, Sheet, Wire,
};
use tiara_format_ports::{Export, Import};

fn example() -> Sheet {
    let start = Point { x: 440, y: 460 };
    let end = Point { x: 390, y: 460 };
    Sheet {
        components: vec![Component {
            reference: "R1".into(),
            library: "Resistor".into(),
            comment: "10k".into(),
            at: Point { x: 455, y: 460 },
            pins: vec![
                Pin {
                    name: "A".into(),
                    designator: "1".into(),
                    at: start,
                    direction: Direction::West,
                },
                Pin {
                    name: "B".into(),
                    designator: "2".into(),
                    at: Point { x: 470, y: 460 },
                    direction: Direction::East,
                },
            ],
        }],
        wires: vec![Wire { start, end }],
        labels: vec![Label {
            at: end,
            text: "IN".into(),
        }],
    }
}

#[test]
fn compound_document_preserves_ownership_and_electrical_endpoints() -> io::Result<()> {
    let mut bytes = Vec::new();
    Altium.export(&example(), &mut bytes)?;
    let doc: SchDoc = Altium.import(&bytes)?;
    let records = doc.records();
    assert_eq!(
        records.iter().map(|r| r.kind).collect::<Vec<_>>(),
        [31, 1, 2, 2, 14, 34, 41, 27, 25]
    );
    for child in &records[2..7] {
        assert_eq!(child.field("OwnerIndex"), Some(b"1".as_slice()));
    }
    assert_eq!(records[2].field("PinConglomerate"), Some(b"34".as_slice()));
    assert_eq!(records[2].field("Location.X"), Some(b"445".as_slice()));
    assert_eq!(records[2].field("PinLength"), Some(b"5".as_slice()));
    assert_eq!(records[7].field("X1"), Some(b"440".as_slice()));
    assert_eq!(records[8].field("Text"), Some(b"IN".as_slice()));
    let mut relay = Vec::new();
    Altium.export(&doc, &mut relay)?;
    assert_eq!(bytes, relay);
    Ok(())
}

#[test]
fn invalid_properties_and_positions_do_not_publish_output() {
    let mut out = Vec::new();
    let mut sheet = example();
    sheet.labels[0].text = "IN|Text=OUT".into();
    assert!(Altium.export(&sheet, &mut out).is_err());
    sheet.labels.clear();
    sheet.components[0].pins[1].designator = "1".into();
    assert!(Altium.export(&sheet, &mut out).is_err());
    sheet.components.clear();
    sheet.wires[0].end.x = i32::MAX;
    assert!(Altium.export(&sheet, &mut out).is_err());
    assert!(out.is_empty());
}

#[test]
fn reject_bad_frames_and_sheet_counts() -> io::Result<()> {
    let mut valid = Vec::new();
    Altium.export(&example(), &mut valid)?;
    for (needle, byte) in [
        ("|Weight=9", b'8'),
        ("|RECORD=31", b'2'),
        ("|RECORD=27", b'X'),
    ] {
        let mut bytes = valid.clone();
        let offset = bytes
            .windows(needle.len())
            .position(|v| v == needle.as_bytes())
            .ok_or_else(|| io::Error::other("Missing test record"))?;
        bytes[offset + needle.len() - 1] = byte;
        assert!(Altium.import(&bytes).is_err());
    }
    assert!(Altium.import(b"not a compound file").is_err());
    Ok(())
}

#[test]
fn external_document_round_trip() -> io::Result<()> {
    let Some(path) = std::env::var_os("TIARA_SCHDOC_SAMPLE") else {
        return Ok(());
    };
    let bytes = std::fs::read(path)?;
    let doc: SchDoc = Altium.import(&bytes)?;
    assert!(doc.records().iter().any(|r| r.kind == 1));
    let mut out = Vec::new();
    Altium.export(&doc, &mut out)?;
    assert_eq!(bytes, out);
    Ok(())
}
