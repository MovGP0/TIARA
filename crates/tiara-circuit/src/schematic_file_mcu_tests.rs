use crate::{
    schematic_document::Sheet,
    schematic_file::{Tsc, TscCompression, decode_container},
};
use tiara_format_ports::{Export, Import};

#[path = "../tests/fixtures/flowchart.rs"]
mod flowchart;

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn replacing_one_of_two_matching_programs_preserves_its_neighbour_and_tail() -> Test {
    let source = flowchart::pair(b"original", b"original");
    let original = Tsc.import(&source)?;
    let [first, second] = original.parts() else {
        return Err("two MCU instances expected".into());
    };
    let (a, b) = (first.id, second.id);
    assert_eq!(first.label, "U1");
    assert_eq!(second.label, "U2");
    assert_eq!(
        first
            .native_macro_drawing()
            .ok_or("missing drawing")?
            .pins
            .len(),
        2
    );
    let unchanged = original.native_mcu(a)?;
    let target = original.native_mcu(b)?;
    assert_eq!(target.revision(), 0x34);
    assert_eq!(target.processor(), "PIC16F73");
    assert_eq!(target.payload(), b"original");
    let mut sheet = Sheet::holding(original);
    sheet.select(b, false);
    sheet.replace_native_mcu(b, &target, b"longer replacement")?;
    assert!(sheet.is_modified());
    let mut data = Vec::new();
    Tsc.export(sheet.document(), &mut data)?;
    assert_eq!(data, flowchart::pair(b"original", b"longer replacement"));
    let reopened = Tsc.import(&data)?;
    assert_eq!(reopened.native_mcu(a)?, unchanged);
    assert_eq!(reopened.native_mcu(b)?.payload(), b"longer replacement");
    sheet.undo();
    assert!(!sheet.is_modified());
    assert_eq!(sheet.document().native_mcu(b)?, target);
    assert!(!sheet.can_undo());
    sheet.redo();
    assert_eq!(sheet.document().native_mcu(b)?, reopened.native_mcu(b)?);
    let current = sheet.document().native_mcu(b)?;
    sheet.replace_native_mcu(b, &current, b"short")?;
    data.clear();
    TscCompression::Zlib.export(sheet.document(), &mut data)?;
    assert!(decode_container(&data)?.compressed());
    assert_eq!(Tsc.import(&data)?.native_mcu(b)?.payload(), b"short");
    Ok(())
}

#[test]
fn wrong_owners_locks_stale_and_noop_edits_leave_history_untouched() -> Test {
    let original = Tsc.import(&flowchart::pair(b"chart", b"chart"))?;
    let (a, b) = (original.parts()[0].id, original.parts()[1].id);
    let target = original.native_mcu(a)?;
    let mut sheet = Sheet::holding(original);
    assert!(sheet.replace_native_mcu(a, &target, b"attempt").is_err());
    sheet.select_all();
    assert!(sheet.replace_native_mcu(a, &target, b"attempt").is_err());
    sheet.select(b, false);
    assert!(sheet.replace_native_mcu(b, &target, b"attempt").is_err());
    sheet.select(a, false);
    assert!(sheet.replace_native_mcu(a, &target, b"").is_err());
    sheet.replace_native_mcu(a, &target, b"chart")?;
    assert!(!sheet.can_undo());
    sheet.set_selection_locked(true);
    assert!(sheet.replace_native_mcu(a, &target, b"attempt").is_err());
    sheet.undo();
    sheet.replace_native_mcu(a, &target, b"accepted")?;
    assert!(sheet.replace_native_mcu(a, &target, b"attempt").is_err());
    assert_eq!(sheet.document().native_mcu(a)?.payload(), b"accepted");
    sheet.undo();
    assert!(!sheet.can_undo());
    Ok(())
}

#[test]
fn modern_macro_requires_its_flowchart_mode_and_keeps_utf16_caption() -> Test {
    let mut source = flowchart::modern_circuit(b"first");
    let mut sheet = Sheet::holding(Tsc.import(&source)?);
    let id = sheet.part_called("U1").ok_or("missing U1")?;
    let target = sheet.document().native_mcu(id)?;
    assert_eq!(target.revision(), 0x3b);
    assert_eq!(target.payload(), b"first");
    sheet.select(id, false);
    sheet.replace_native_mcu(id, &target, b"second")?;
    let mut bytes = Vec::new();
    Tsc.export(sheet.document(), &mut bytes)?;
    assert_eq!(bytes, flowchart::modern_circuit(b"second"));
    let mode = offset(&source, b"Flowchart")?;
    source[mode] = b'X';
    assert!(Tsc.import(&source)?.native_mcu(id).is_err());
    Ok(())
}

fn offset(data: &[u8], expected: &[u8]) -> Result<usize, &'static str> {
    data.windows(expected.len())
        .position(|field| field == expected)
        .ok_or("missing fixture field")
}

#[test]
fn no_binding_through_a_duplicate_key_or_unverified_wrapper() -> Test {
    let mut duplicate = flowchart::pair(b"one", b"two");
    let start = offset(&duplicate, b"TIARA_UNIT_2")?;
    duplicate[start + 11] = b'1';
    let doc = Tsc.import(&duplicate)?;
    for part in doc.parts() {
        assert!(doc.native_mcu(part.id).is_err());
    }

    let original = flowchart::circuit(b"program");
    let start = offset(&original, b"program")?;
    for (index, value) in [
        (offset(&original, &[0x11, 1, 0x34, 0])? + 2, 0x35),
        (offset(&original, b"PIC16F73")?, b'X'),
        (start - 1, 1),     // shared instance
        (start - 18, b'X'), // malformed lock
        (start + 7 + 5, 1), // invalid property table length
    ] {
        let mut bytes = original.clone();
        bytes[index] = value;
        let doc = Tsc.import(&bytes)?;
        assert!(
            doc.native_mcu(doc.parts()[0].id).is_err(),
            "unexpected binding at {index}"
        );
        let mut saved = Vec::new();
        Tsc.export(&doc, &mut saved)?;
        assert_eq!(saved, bytes);
    }
    Ok(())
}
