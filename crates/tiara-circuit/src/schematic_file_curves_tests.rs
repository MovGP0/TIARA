use super::super::{checked, decode, decode_container, empty_container, encode_container};
use super::*;
use crate::schematic_document::Sheet;

type Result = std::result::Result<(), Box<dyn std::error::Error>>;

fn formula(name: &str, text: &str, x: Option<&str>) -> SavedCurve {
    SavedCurve {
        name: name.into(),
        expression: text.into(),
        x_expression: x.map(str::to_owned),
        inputs: vec![],
    }
}

#[test]
fn old_names_and_other_domains_survive_replacement_deletion_and_undo() -> Result {
    let mut container = empty_container();
    let sweep = b"\x04\0\0\0Half\x01\0\0\x01\0\0\0\x07V(x)/2\0\0\0\0\0\0\0\0\0\x02";
    let complex = b"\x02\0\0\0AC\x01\0\0\x01\0\0\0\x05V(s)\0\0\0\0\0\0\0\0\0\x04";
    let mut data = 2_u32.to_le_bytes().to_vec();
    data.extend(sweep);
    data.extend(complex);
    container.records.push(NativeRecord {
        tag: TAG,
        version: 0x10,
        data,
    });
    let source = encode_container(&container)?;
    let mut sheet = Sheet::holding(decode(&source)?);
    let initial = formula("Half", "V(x)/2", None);
    assert_eq!(sheet.document().saved_curves("sweep"), &[initial]);
    assert_eq!(
        sheet.document().saved_curves("frequency"),
        &[formula("AC", "V(s)", None)]
    );
    let next = formula("Twice", "V(x)*2", None);
    sheet.set_saved_curves("sweep", vec![next.clone()])?;
    assert!(sheet.is_modified());
    let saved = checked::encode(&sheet.project_document())?.0;
    assert_eq!(decode(&saved)?.saved_curves("sweep"), &[next]);
    assert!(decode_container(&saved)?.records[1].data.ends_with(complex));
    sheet.set_saved_curves("sweep", vec![])?;
    let removed = checked::encode(&sheet.project_document())?.0;
    let record = &decode_container(&removed)?.records[1];
    assert_eq!(&record.data[4..], complex);
    assert_eq!(record.data[0], 1);
    let updated = formula("Gain", "Tap(s)/Drive(s)", None);
    sheet.set_saved_curves("frequency", vec![updated.clone()])?;
    let changed = checked::encode(&sheet.project_document())?.0;
    assert_eq!(decode(&changed)?.saved_curves("frequency"), &[updated]);
    assert_eq!(decode_container(&changed)?.records[1].data.last(), Some(&4));
    sheet.undo();
    sheet.undo();
    sheet.undo();
    assert!(!sheet.is_modified());
    assert_eq!(checked::encode(&sheet.project_document())?.0, source);
    Ok(())
}

#[test]
fn wide_ac_formula_round_trip_preserves_unverified_modes_and_xy_layouts() -> Result {
    let mut data = 4_u32.to_le_bytes().to_vec();
    let entry = b"\x01\0\0\0G\0\x01\0\0\x01\0\0\0\x09Tap(s)*2\0\0\0\0\0\0\0\0\0";
    for mode in [7, 8] {
        data.extend(entry);
        data.push(mode);
    }
    data.extend(b"\x01\0\0\0Z\0\x01\x01\0");
    data.extend(b"\x01\0\0\0\x05A(s)\0\0\0\0\0\x01\0\0\0\x05B(s)\0\0\0\0\0\x04");
    let opaque = data[4..].to_vec();
    data.extend(entry);
    data.push(4);
    let mut records = vec![NativeRecord {
        tag: TAG,
        version: 0x11,
        data,
    }];
    let original = Curves::from([("frequency".into(), vec![formula("G", "Tap(s)*2", None)])]);
    assert_eq!(read(&records), original);
    let xy = Curves::from([("frequency".into(), vec![formula("G", "A(s)", Some("B(s)"))])]);
    let before = records.clone();
    assert!(update(&mut records, &xy).is_err());
    assert_eq!(records, before);
    update(&mut records, &Curves::new())?;
    assert_eq!(records[0].data[..4], 3_u32.to_le_bytes());
    assert_eq!(records[0].data[4..], opaque);
    assert!(read(&records).is_empty());
    update(&mut records, &original)?;
    assert_eq!(records, before);
    Ok(())
}

#[test]
fn wide_names_xy_order_and_native_lengths_are_checked_before_writes() -> Result {
    let mut bytes = 1_u32.to_le_bytes().to_vec();
    bytes.extend(b"\x01\0\0\0\xa9\x03\x01\x01\0");
    bytes.extend(b"\x01\0\0\0\x05A(t)\0\0\0\0\0\x01\0\0\0\x05B(t)\0\0\0\0\0\x03");
    let mut records = vec![NativeRecord {
        tag: TAG,
        version: 0x11,
        data: bytes,
    }];
    let expected = Curves::from([("time".into(), vec![formula("Ω", "B(t)", Some("A(t)"))])]);
    assert_eq!(read(&records), expected);
    let mut fresh = vec![];
    update(&mut fresh, &expected)?;
    assert_eq!(fresh, records);
    for text in ["A".repeat(255), "Δ(t)".into()] {
        let before = records.clone();
        let invalid = Curves::from([("time".into(), vec![formula("Z", &text, None)])]);
        assert!(update(&mut records, &invalid).is_err());
        assert_eq!(records, before);
    }
    records[0].data.pop();
    let before = records.clone();
    update(&mut records, &Curves::new())?;
    assert!(update(&mut records, &expected).is_err());
    assert_eq!(records, before);
    Ok(())
}
