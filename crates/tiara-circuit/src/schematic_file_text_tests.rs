use std::io;
use std::path::Path;

use super::{circuit, component, record, schematic_file_clipboard_tests::stream};
use crate::equation_text::TextFormat;
use crate::schematic_document::{PasteLabels, Point, Sheet, WireKind};
use crate::schematic_file::{
    Error, checked, decode, decode_clipboard, decode_container, decode_embedded_container,
    encode_clipboard, read_i16, texts,
};

fn example(name: &str) -> io::Result<Vec<u8>> {
    std::fs::read(
        Path::new(env!("TIARA_TEST_FIXTURES"))
            .to_path_buf()
            .join(name),
    )
}

#[test]
fn native_text_reads_file_annotations_with_font_and_native_anchor()
-> Result<(), Box<dyn std::error::Error>> {
    let circuit = decode(&example("notes/labels.tsc")?)?;
    let title = circuit.notes().first().ok_or("Missing Unicode title")?;
    assert_eq!(title.text, "Test bench Δ");
    assert_eq!(title.text_format, TextFormat::Plain);
    assert_eq!(title.at, Point::new(23, 3));
    let native = title.native_text.as_ref().ok_or("Missing Unicode font")?;
    assert_eq!(native.sub_grid, [3, 0]);
    assert_eq!(native.font_family, "Arial");
    assert_eq!(
        (native.font_size, native.font_style, native.font_color),
        (14, 1, 0x0080_0080)
    );
    assert_eq!(native.background, None);
    assert_eq!(native.line_attributes, [0]);
    assert!(
        circuit.notes().iter().any(|note| {
            note.text.starts_with("Ratio = ") && note.text_format == TextFormat::Tina
        })
    );

    let legacy = decode(&example("notes/legacy.tsc")?)?;
    let title = legacy.notes().first().ok_or("Missing legacy title")?;
    assert_eq!(title.text, "Probe's gain");
    let native = title.native_text.as_ref().ok_or("Missing legacy font")?;
    assert_eq!(
        (
            native.font_family.as_str(),
            native.font_size,
            native.font_style
        ),
        ("Arial", 16, 1)
    );
    Ok(())
}

#[test]
fn native_text_records_survive_unrelated_writes_and_opaque_versions_keep_order()
-> Result<(), Box<dyn std::error::Error>> {
    let kept = record(texts::TAG, 0x103, b"future text body");
    let container = decode_container(&example("notes/labels.tsc")?)?;
    let title = container
        .records
        .iter()
        .find(|record| record.tag == texts::TAG)
        .ok_or("Missing title record")?;
    let mut payload = kept;
    let incomplete = [0, 0, 0, 0, 0x70, 0];
    payload.extend(record(texts::TAG, 0x102, &incomplete));
    payload.extend(record(title.tag, title.version, &title.data));
    payload.extend(component());
    payload.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(decode(&circuit(&payload, false))?);
    assert_eq!(sheet.document().notes().len(), 1);
    assert_eq!(sheet.document().parts().len(), 1);
    assert_eq!(sheet.document().opaque_native_text_records(), 2);
    sheet.draw_wire(Point::new(1, 2), Point::new(4, 2), WireKind::Wire);
    let saved = checked::encode(sheet.document())?.0;
    let records = decode_container(&saved)?.records;
    assert_eq!(records[0].version, 0x103);
    assert_eq!(records[0].data, b"future text body");
    assert_eq!(records[1].data, incomplete);
    assert_eq!(&records[2], title);
    assert_eq!(decode(&saved)?.notes(), sheet.document().notes());
    Ok(())
}

#[test]
fn native_text_clipboard_translates_outer_anchor_and_retains_the_exact_body()
-> Result<(), Box<dyn std::error::Error>> {
    let mut source = Sheet::holding(decode(&example("notes/labels.tsc")?)?);
    let title = source.document().notes().first().ok_or("Missing title")?;
    let id = title.id;
    source.select(id, false);
    source.capture_selection()?;
    let bytes = encode_clipboard(source.clipboard())?;
    let selection = decode_clipboard(&bytes, None)?;
    assert_eq!(encode_clipboard(&selection)?, bytes);
    assert_eq!(selection.anchor(), Point::new(23, 3));

    let blank = decode(&circuit(&record(0xff, 0, &[]), false))?;
    let mut target = Sheet::holding(blank);
    target.set_clipboard(selection);
    assert!(
        target
            .paste_selection_with_labels(Point::new(4100, 0), PasteLabels::Preserve)
            .is_err()
    );
    assert!(target.document().is_empty() && !target.can_undo());
    target.paste_selection_with_labels(Point::new(-24, 1), PasteLabels::Preserve)?;
    let saved = checked::encode(target.document())?.0;
    let original = decode_embedded_container(&bytes)?.records;
    let placed = decode_container(&saved)?.records;
    assert_eq!(read_i16(&placed[0].data, 0), Some(-5));
    assert_eq!(read_i16(&placed[0].data, 2), Some(32));
    let identity_at = texts::decode(&original[1])?
        .and_then(|note| note.identity_at)
        .ok_or("Missing title identity")?;
    assert_eq!(
        &placed[0].data[4..identity_at],
        &original[1].data[4..identity_at]
    );
    assert_ne!(
        &placed[0].data[identity_at..],
        &original[1].data[identity_at..]
    );
    let reopened = decode(&saved)?;
    assert_eq!(reopened.notes()[0].at, Point::new(-1, 4));
    assert_eq!(reopened.notes()[0].text, "Test bench Δ");
    target.paste_selection_with_labels(Point::new(0, 0), PasteLabels::Preserve)?;
    let repeated = decode_container(&checked::encode(target.document())?.0)?.records;
    assert_eq!(repeated[0], placed[0]);
    assert_ne!(
        &repeated[0].data[identity_at..],
        &repeated[1].data[identity_at..]
    );
    target.undo();
    target.undo();
    assert!(target.document().is_empty());

    let mut malformed = original[1].data.clone();
    malformed.pop();
    assert!(matches!(
        decode_clipboard(&stream(&record(texts::TAG, 0x102, &malformed)), None),
        Err(Error::Corrupt(_))
    ));
    Ok(())
}

#[test]
fn native_text_creation_distinguishes_literal_commands_from_equations_and_keeps_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::holding(decode(&circuit(&record(0xff, 0, &[]), false))?);
    let source = "Ω = \\f(1,2)\r\n🧪\n";
    let id = sheet.write_native_text(source.into(), Point::new(-2, 4), TextFormat::Plain)?;
    let formula = sheet.write_native_text("\\f(1,2)".into(), Point::new(0, 5), TextFormat::Tina)?;
    let saved = checked::encode(sheet.document())?.0;
    let original = decode_container(&saved)?.records;
    let reopened = decode(&saved)?;
    assert_eq!(reopened.notes()[0].text, source.replace("\r\n", "\n"));
    assert_eq!(reopened.notes()[0].text_format, TextFormat::Plain);
    assert_eq!(reopened.notes()[1].text_format, TextFormat::Tina);
    assert_eq!(sheet.document().notes()[1].id, formula);

    sheet.replace_text(id, "Voltage = \\f(3,2)".into(), TextFormat::Tina)?;
    let changed = checked::encode(sheet.document())?.0;
    let edited = decode_container(&changed)?.records;
    let before = texts::decode(&original[0])?.ok_or("Missing original note")?;
    let after = texts::decode(&edited[0])?.ok_or("Missing edited note")?;
    let original_identity = before
        .identity_at
        .ok_or("Missing original title identity")?;
    let edited_identity = after.identity_at.ok_or("Missing edited title identity")?;
    assert_eq!(
        &original[0].data[original_identity..],
        &edited[0].data[edited_identity..]
    );
    assert_eq!(before.at, after.at);
    assert_eq!(before.native.font_family, after.native.font_family);
    assert_eq!(before.native.font_color, after.native.font_color);
    assert_eq!(after.native.line_attributes, [0]);
    assert_eq!(after.text, "Voltage = \\f(3,2)");
    assert_eq!(after.text_format, TextFormat::Tina);
    assert_eq!(edited[1], original[1]);
    Ok(())
}

#[test]
fn native_text_edit_preserves_legacy_style_when_unicode_requires_a_newer_text_revision()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::holding(decode(&example("notes/legacy.tsc")?)?);
    let original = sheet
        .document()
        .notes()
        .first()
        .ok_or("Missing legacy title")?
        .clone();
    sheet.replace_text(original.id, "Probe’s gain".into(), TextFormat::Plain)?;
    let short = decode_container(&checked::encode(sheet.document())?.0)?.records;
    let short = short
        .iter()
        .find(|record| record.tag == texts::TAG)
        .ok_or("Missing updated short record")?;
    assert!(matches!(read_i16(&short.data, 4), Some(0x30 | 0x40)));
    sheet.replace_text(original.id, "Gain Ω 🧪".into(), TextFormat::Plain)?;
    let saved = checked::encode(sheet.document())?.0;
    let container = decode_container(&saved)?;
    let changed = container
        .records
        .iter()
        .find(|record| record.tag == texts::TAG)
        .ok_or("Missing promoted record")?;
    assert_eq!(changed.version, 0x101);
    assert_eq!(read_i16(&changed.data, 4), Some(0x50));
    let reopen = decode(&saved)?;
    let note = reopen.notes().first().ok_or("Missing changed title")?;
    assert_eq!(note.native_text, original.native_text);
    assert_eq!(note.at, original.at);
    assert_eq!(note.text, "Gain Ω 🧪");
    Ok(())
}
