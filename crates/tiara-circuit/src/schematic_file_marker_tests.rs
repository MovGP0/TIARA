use super::*;
use crate::schematic_document::{AnalysisMarker, NoteKind};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn legacy_marker_labels_preserve_placement_and_reject_missing_caption_blocks() -> TestResult {
    let mut payload = record(
        0x0101,
        0x11,
        &[
            3, 0, 7, 0, 2, 0, 6, 0, 1, 2, b'A', 0, 0xff, 0xff, 8, 0, 0x28, 0,
        ],
    );
    // Both the unsupported negative subtype and an absent caption block are
    // read-only. An empty but present caption can still be edited.
    payload.extend(record(
        0x0101,
        0x11,
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0xfe, 0xff, 0, 0, 8, 0],
    ));
    payload.extend(record(0x0102, 0x11, &[0, 0, 0, 0, 0, 0, 8, 0, 0, 0]));
    payload.extend(record(0xff, 0, &[]));
    let original = circuit(&payload, true);
    let mut sheet = Sheet::holding(decode(&original)?);
    let notes = sheet.document().notes().to_vec();
    for note in &notes[1..] {
        assert!(!note.can_set_marker_label());
        assert!(sheet.set_marker_label(note.id, "no".into()).is_err());
    }
    let id = notes[0].id;
    sheet.set_marker_label(id, "Entrée:3".into())?;
    let (written, _) = super::super::checked::encode(sheet.document())?;
    let before = decode_container(&original)?;
    let after = decode_container(&written)?;
    assert_eq!(before.records[0].version, after.records[0].version);
    assert_eq!(&before.records[0].data[..9], &after.records[0].data[..9]);
    assert_eq!(&after.records[0].data[9..19], b"\x09Entr\xe9e:3\0");
    assert_eq!(&before.records[0].data[12..], &after.records[0].data[19..]);
    assert_eq!(decode(&written)?.notes(), sheet.document().notes());
    sheet.undo();
    assert_eq!(super::super::checked::encode(sheet.document())?.0, original);
    sheet.redo();
    assert_eq!(super::super::checked::encode(sheet.document())?.0, written);
    sheet.set_marker_label(id, "Ω".into())?;
    assert!(super::super::checked::encode(sheet.document()).is_err());
    Ok(())
}

#[test]
fn native_marker_fixtures_preserve_both_points_and_original_bytes() -> TestResult {
    let examples = Path::new(env!("TIARA_EXAMPLES")).join("Interpreter");
    for (name, points) in [
        ("EULER.TSC", [(23, 20, 23, 25), (28, 20, 28, 25)]),
        ("TIMEDIAG.TSC", [(23, 30, 28, 30), (18, 20, 23, 20)]),
    ] {
        let bytes = std::fs::read(examples.join(name))?;
        let document = decode(&bytes)?;
        let markers = document.notes().iter().filter(|note| note.marker.is_some());
        assert_eq!(markers.clone().count(), 2);
        for ((note, (x, y, rx, ry)), (kind, subtype)) in markers
            .zip(points)
            .zip([(NoteKind::Input, -1), (NoteKind::Output, 0)])
        {
            assert_eq!(note.kind, kind);
            assert_eq!(note.at, Point::new(x, y));
            assert_eq!(
                note.marker,
                Some(AnalysisMarker {
                    reference: Point::new(rx, ry),
                    subtype
                })
            );
        }
        assert_eq!(super::super::checked::encode(&document)?.0, bytes);
    }
    Ok(())
}

#[test]
fn native_marker_moves_keep_legacy_caption_bytes_and_following_ids() -> TestResult {
    // Independent revision 0x11 input record with a Latin-1 caption and
    // separate caption placement bytes. The paired output uses Unicode.
    let mut payload = record(
        0x0101,
        0x11,
        &[
            0xe8, 0xff, 0x10, 0, 3, 0, 6, 0, 0, 4, b'I', b'n', b'1', 0, 0xff, 0xff, 0, 0, 0x28, 0,
        ],
    );
    payload.extend(record(
        0x0102,
        0x11,
        &[
            0x20, 0, 0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x30, 0, 0x10, 0,
        ],
    ));
    payload.extend(record(0xff, 0, &[]));
    let bytes = circuit(&payload, true);
    let mut sheet = Sheet::holding(decode(&bytes)?);
    let input = sheet.document().notes()[0].id;
    let output = sheet.document().notes()[1].id;
    assert_eq!(sheet.document().notes()[0].text, "In1");
    sheet.select(input, false);
    sheet.move_selection(3, -2);
    sheet.undo();
    assert_eq!(sheet.document().notes(), decode(&bytes)?.notes());
    sheet.redo();
    let (written, ids) = super::super::checked::encode(sheet.document())?;
    let container = decode_container(&written)?;
    assert_eq!(ids, [input.number(), output.number()]);
    assert_eq!(
        &container.records[0].data[4..14],
        &decode_container(&bytes)?.records[0].data[4..14]
    );
    assert_eq!(
        container.records[1].data,
        decode_container(&bytes)?.records[1].data
    );
    let opened = decode(&written)?;
    assert_eq!(opened.notes()[0].at, Point::new(0, 0));
    assert_eq!(
        opened.notes()[0].marker,
        Some(AnalysisMarker {
            reference: Point::new(3, 3),
            subtype: -1
        })
    );

    sheet.retain_native_source(&written, &ids);
    sheet.select(input, false);
    sheet.delete_selection();
    let (written, ids) = super::super::checked::encode(sheet.document())?;
    assert_eq!(ids, [output.number()]);
    assert_eq!(decode(&written)?.notes()[0].kind, NoteKind::Output);
    Ok(())
}

#[test]
fn new_analysis_markers_use_native_records_and_survive_tsm_round_trip() -> TestResult {
    let mut sheet = Sheet::default();
    assert!(
        sheet
            .place_analysis_marker(NoteKind::Input, Point::new(0, 0), Point::new(0, 0))
            .is_none()
    );
    assert!(!sheet.document().is_modified());
    let marker = sheet
        .place_analysis_marker(NoteKind::Output, Point::new(-8, -3), Point::new(101, -5))
        .ok_or("Missing output marker")?;
    let serialized = serde_json::to_string(sheet.document())?;
    let decoded: crate::schematic_document::Document = serde_json::from_str(&serialized)?;
    assert_eq!(decoded.notes(), sheet.document().notes());
    assert!(crate::netlist::nets(&decoded).is_empty());
    let (bytes, _) = super::super::checked::encode(&decoded)?;
    let container = decode_container(&bytes)?;
    let record = container
        .records
        .iter()
        .find(|record| record.tag == 0x0102)
        .ok_or("Missing native output marker record")?;
    assert_eq!((record.tag, record.version), (0x0102, 0x11));
    assert_eq!(&record.data[..4], &[0xc0, 0xff, 0xe8, 0xff]);
    assert_eq!(
        &record.data[record.data.len() - 6..],
        &[0, 0, 0x28, 0x03, 0xd8, 0xff]
    );

    let old = sheet.write(NoteKind::Input, Point::new(5, 1));
    let old_tsm = serde_json::to_value(sheet.document())?;
    assert!(old_tsm["notes"][1].get("marker").is_none());
    let reopened: crate::schematic_document::Document = serde_json::from_value(old_tsm)?;
    assert_eq!(reopened.notes()[0].id, marker);
    assert_eq!(reopened.notes()[1].id, old);
    assert!(reopened.notes()[1].marker.is_none());
    assert_eq!(
        super::super::checked::encode(&reopened).unwrap_err(),
        Error::NativeWriteUnsupported
    );
    Ok(())
}
