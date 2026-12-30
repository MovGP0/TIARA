use super::{NativeRecord, SerialSequence, Sheet, TAG, read_memo};
use crate::schematic_document::{Document, Point};
use crate::schematic_file::{
    END_RECORD_TAG, checked, decode, decode_container, empty_container, encode_container,
};

type Test = Result<(), Box<dyn std::error::Error>>;

fn record(data: Vec<u8>) -> NativeRecord {
    NativeRecord {
        tag: TAG,
        version: 0x11,
        data,
    }
}

fn file(records: Vec<NativeRecord>) -> Result<Vec<u8>, crate::schematic_file::Error> {
    let mut container = empty_container();
    container.records.extend(records);
    container.records.push(NativeRecord {
        tag: END_RECORD_TAG,
        version: 0,
        data: vec![],
    });
    encode_container(&container)
}

fn sequence(enabled: bool) -> SerialSequence {
    SerialSequence {
        enabled,
        text: "0, \"µ€\"\n\n1m, 0x41\n".into(),
    }
}

#[test]
fn edit_native_memo_preserves_neighbor_lists_and_undo() -> Test {
    // Nonempty UTF-16 prefix, opaque word, then two memo entries.
    let mut prefix = vec![2, 0, 0, 0, 0x41, 0, 0x42, 0];
    prefix.extend([0; 12]);
    prefix.extend([1, 2, 3, 4]);
    let mut bytes = prefix.clone();
    bytes.extend([2, 0, 0, 0, 1, 0, 0, 0, b'1', 0, 0, 0, 0, 6, 0, 0, 0]);
    bytes.extend(b"0, \"A\"");
    bytes.extend([0; 4]);
    let mut tail = vec![1, 0, 0, 0, 2, 0, 0, 0, 0xfe, 0x80, 1, 2, 3, 4];
    tail.extend([0; 8]);
    bytes.extend(&tail);
    let sibling = NativeRecord {
        tag: 0xf486,
        version: 0x21,
        data: vec![0x7d, 0x9a],
    };
    let original = file(vec![record(bytes), sibling.clone()])?;
    let mut sheet = Sheet::holding(decode(&original)?);
    let initial = sheet.serial_sequence()?;
    assert!(initial.enabled);
    assert_eq!(initial.text, "0, \"A\"");
    assert_eq!(checked::encode(sheet.document())?.0, original);
    for enabled in [false, true] {
        let next = sequence(enabled);
        sheet.set_serial_sequence(next.clone())?;
        let (saved, _) = checked::encode(sheet.document())?;
        let container = decode_container(&saved)?;
        let updated = &container.records[1];
        assert_eq!(container.records[2], sibling);
        assert!(updated.data.starts_with(&prefix) && updated.data.ends_with(&tail));
        assert!(updated.data.windows(2).any(|s| s == [0xb5, 0x80]));
        assert_eq!(Sheet::holding(decode(&saved)?).serial_sequence()?, next);
        sheet.undo();
        assert_eq!(sheet.serial_sequence()?, initial);
        assert!(!sheet.is_modified());
    }
    Ok(())
}

#[test]
fn absent_ambiguous_and_unknown_records_remain_opaque() -> Test {
    let empty = record(vec![0; 36]);
    let mut old = empty.clone();
    old.version = 0x10;
    old.data.truncate(20);
    let mut flag = vec![0; 20];
    flag.extend([1, 0, 0, 0, 1, 0, 0, 0, b'0', 0, 0, 0, 0]);
    flag.extend([0; 12]);
    for len in 0..flag.len() {
        assert!(read_memo(&record(flag[..len].to_vec())).is_err());
    }
    let mut sheet = Sheet::holding(decode(&file(vec![empty.clone()])?)?);
    sheet.set_serial_sequence(SerialSequence::default())?;
    assert!(!sheet.can_undo());
    sheet.set_serial_sequence(sequence(false))?;
    assert_eq!(sheet.serial_sequence()?, sequence(false));
    sheet.undo();
    assert!(
        sheet
            .set_serial_sequence(SerialSequence {
                enabled: true,
                text: "☀".into()
            })
            .is_err()
    );
    assert!(sheet.can_redo());
    let mut invalid = vec![vec![], vec![old], vec![empty.clone(), empty]];
    assert_eq!(
        read_memo(&record(flag.clone()))?.sequence,
        SerialSequence::default()
    );
    for (offset, value) in [(0, 255), (20, 255), (24, 255), (28, b'?'), (29, 1), (33, 1)] {
        let mut bytes = flag.clone();
        bytes[offset] = value;
        invalid.push(vec![record(bytes)]);
    }
    for records in invalid {
        let bytes = file(records)?;
        let mut sheet = Sheet::holding(decode(&bytes)?);
        assert!(sheet.serial_sequence().is_err());
        assert!(sheet.set_serial_sequence(sequence(true)).is_err());
        assert!(!sheet.is_modified() && !sheet.can_undo());
        assert_eq!(checked::encode(sheet.document())?.0, bytes);
    }
    Ok(())
}

#[test]
fn only_persistent_draft_scopes_own_sequences() -> Test {
    let mut sheet = Sheet::default();
    sheet.set_serial_sequence(sequence(false))?;
    let instance = sheet.place("Macro", Point::default());
    sheet.load_macro_body(instance, Document::default());
    sheet.mark_saved();
    assert!(sheet.enter_macro());
    assert_eq!(sheet.serial_sequence()?, SerialSequence::default());
    sheet.set_serial_sequence(sequence(true))?;
    assert!(sheet.leave_macro());
    assert_eq!(sheet.serial_sequence()?, sequence(false));
    let project: Document =
        serde_json::from_slice(&serde_json::to_vec(&sheet.project_document())?)?;
    assert_eq!(
        Sheet::holding(project.macro_body(instance).ok_or("body")?.clone()).serial_sequence()?,
        sequence(true)
    );
    sheet.undo();
    assert!(!sheet.is_modified());
    sheet.place("R", Point::default());
    assert!(sheet.enter_macro());
    assert!(sheet.set_serial_sequence(sequence(true)).is_err());
    assert!(sheet.leave_macro());
    assert_eq!(sheet.serial_sequence()?, sequence(false));
    Ok(())
}
