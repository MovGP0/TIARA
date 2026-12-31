use std::io;
use std::path::Path;

use super::{circuit, component, record, schematic_file_clipboard_tests::stream};
use crate::equation_text::TextFormat;
use crate::schematic_document::{PasteLabels, Point, Sheet, TextAppearance, TextBorder, WireKind};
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
fn native_spice_note_preserves_opaque_bytes_and_avoids_partial_edits()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_document::SpiceTextAction;
    use crate::schematic_file::{encode_container, spice_command_text};
    use crate::spice_commands::CommandRow;
    // Turn the authored fixture's plain revision 0x60 note into a mode-4
    // paragraph independently of the editor and its new-note writer.
    let mut container = decode_container(&example("notes/links.tsc")?)?;
    let at = container
        .records
        .iter()
        .position(|r| r.tag == 0x106)
        .ok_or("note")?;
    let data = &mut container.records[at].data;
    assert_eq!(&data[68..72], &1_u32.to_le_bytes());
    let end = 80 + 2 * usize::try_from(u32::from_le_bytes(data[72..76].try_into()?))?;
    let text = ".TRAN 1m 10m";
    let mut paragraph = u32::try_from(text.len())?.to_le_bytes().to_vec();
    paragraph.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    paragraph.extend([7, 0, 0, 0, 4]);
    let suffix = data[end + 1..].to_vec();
    data.splice(72..=end, paragraph);
    let mut sheet = Sheet::holding(decode(&encode_container(&container)?)?);
    let row = CommandRow {
        command: ".AC".into(),
        value: "DEC 3 1 1k".into(),
    };
    let initial = sheet.document().clone();
    for rejected in [
        vec![],
        vec![row.clone(), row.clone()],
        vec![CommandRow {
            command: ".TRAN".into(),
            value: "1m\n2m".into(),
        }],
    ] {
        assert!(
            sheet
                .write_native_spice_note(&rejected, SpiceTextAction::Accept)
                .is_err()
        );
        assert!(initial.same_contents(sheet.document()) && !sheet.can_undo());
    }
    assert!(sheet.write_native_spice_note(std::slice::from_ref(&row), SpiceTextAction::Accept)?);
    let bytes = checked::encode(sheet.document())?.0;
    assert_eq!(
        spice_command_text(&decode(&bytes)?)?,
        Some(".AC DEC 3 1 1k")
    );
    let saved = decode_container(&bytes)?;
    assert_eq!(saved.records.len(), container.records.len());
    for (index, (old, new)) in container.records.iter().zip(&saved.records).enumerate() {
        if index == at {
            assert_eq!(old.version, new.version);
            assert_eq!(&old.data[..72], &new.data[..72]);
            assert!(new.data.ends_with(&suffix));
            let mode = new.data.len() - suffix.len() - 1;
            assert_eq!(&new.data[mode - 4..=mode], &[7, 0, 0, 0, 4]);
        } else {
            assert_eq!(old, new);
        }
    }
    sheet.undo();
    assert!(sheet.document().same_contents(&initial));
    container.records.insert(at, container.records[at].clone());
    let mut duplicate = Sheet::holding(decode(&encode_container(&container)?)?);
    assert!(
        duplicate
            .write_native_spice_note(&[row], SpiceTextAction::Accept)
            .is_err()
    );
    assert!(!duplicate.can_undo());
    Ok(())
}

#[test]
fn native_spice_add_rejects_unrepresentable_positions_and_embedded_newlines()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::schematic_document::SpiceTextAction;
    use crate::schematic_file::{new_document, spice_command_text};
    use crate::spice_commands::CommandRow;
    let mut sheet = Sheet::holding(new_document()?);
    let mut row = CommandRow {
        command: ".TRAN".into(),
        value: "1u 20u".into(),
    };
    let add = |x| SpiceTextAction::Place {
        at: Point::new(x, 7),
    };
    assert!(
        sheet
            .write_native_spice_note(std::slice::from_ref(&row), add(i32::MAX))
            .is_err()
    );
    row.value.push('\r');
    assert!(
        sheet
            .write_native_spice_note(std::slice::from_ref(&row), add(2))
            .is_err()
    );
    assert!(!sheet.can_undo() && !sheet.is_modified());
    row.value = "1u 20u ; µs".into();
    assert!(sheet.write_native_spice_note(std::slice::from_ref(&row), add(2))?);
    assert!(!sheet.write_native_spice_note(&[row], add(9))?);
    let doc = decode(&checked::encode(sheet.document())?.0)?;
    assert_eq!(doc.notes()[0].at, Point::new(2, 7));
    assert_eq!(spice_command_text(&doc)?, Some(".TRAN 1u 20u ; µs"));
    sheet.undo();
    assert!(!sheet.can_undo() && !sheet.is_modified());
    Ok(())
}

#[test]
fn python_script_exports_as_a_literal_subtype_seven_without_changing_the_draft()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::{schematic_file, symbol_library::SymbolLibrary};
    let mut sheet = Sheet::default();
    let source = "print(r'\\f(Ω,1)')\n# Hide from here\n";
    let at = Point::new(-2, 6);
    let mut style = TextAppearance::native_default();
    let font = style.properties.as_mut().ok_or("Missing font")?;
    font.font_family = "Consolas".into();
    font.font_size = 13;
    font.font_style = 3;
    sheet.write_python_script(source.into(), at, false, style.clone())?;
    let original = sheet.document().notes()[0].clone();
    let mut symbols = SymbolLibrary::default();
    let bytes = schematic_file::export_circuit(sheet.document(), &mut symbols)?;
    assert_eq!(&sheet.document().notes()[0], &original);
    let record = decode_container(&bytes)?
        .records
        .into_iter()
        .find(|r| r.tag == texts::TAG)
        .ok_or("Missing text record")?;
    assert!(record.data.windows(9).any(|w| w == b"\x07\x07Symbol\0"));
    let reopened = decode(&bytes)?;
    let note = &reopened.notes()[0];
    assert_eq!(note.at, at);
    assert_eq!(note.text_appearance(), style);
    assert!(note.is_python_script());
    assert_eq!(note.literal_display_text(), source);
    assert!(schematic_file::spice_command_text(&reopened)?.is_none());
    assert_eq!(checked::encode(&reopened)?.0, bytes);
    Ok(())
}

#[test]
fn native_text_removes_border_and_background_without_rewriting_unrelated_bytes()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut object, _) = texts::create(Point::new(1, 2), "Note", TextFormat::Plain)?;
    // Locate the original fields by the counted Symbol name and first flag.
    let start = object
        .data
        .windows(8)
        .position(|bytes| bytes == b"\x07Symbol\0")
        .ok_or("Missing symbol font")?
        + 8;
    object.data[start + 4..start + 8].copy_from_slice(&0x00ab_cdef_u32.to_le_bytes());
    // The projected integer percent must not quantize an unrelated edit.
    object.data[start + 16..start + 24].copy_from_slice(&0.513_744_f64.to_le_bytes());
    let mut payload = record(object.tag, object.version, &object.data);
    payload.extend(record(0xff, 0, &[]));
    let input = circuit(&payload, false);
    let mut sheet = Sheet::holding(decode(&input)?);
    let note = sheet.document().notes()[0].clone();
    let mut staging = note.text_appearance();
    assert_eq!(staging.background, Some(0x00ab_cdef));
    assert_eq!(staging.border, TextBorder::Solid);
    staging.background = None;
    staging.border = TextBorder::None;
    assert_eq!(checked::encode(sheet.document())?.0, input);
    assert!(!sheet.can_undo());
    sheet.replace_styled_text(
        note.id,
        note.text.clone(),
        note.text_format,
        staging.clone(),
    )?;
    let bytes = checked::encode(sheet.document())?.0;
    let reopened = decode(&bytes)?;
    assert_eq!(reopened.notes()[0].text_appearance(), staging);
    let mut expected = object.data;
    expected[start] = 0;
    expected[start + 8] = 0;
    assert_eq!(decode_container(&bytes)?.records[0].data, expected);
    sheet.replace_styled_text(note.id, note.text.clone(), note.text_format, staging)?;
    sheet.undo();
    assert_eq!(&sheet.document().notes()[0], &note);
    assert!(!sheet.can_undo());
    sheet.redo();
    assert_eq!(checked::encode(sheet.document())?.0, bytes);
    Ok(())
}

#[test]
fn native_text_dotted_solid_and_background_switch_independently_on_legacy_and_current_records()
-> Result<(), Box<dyn std::error::Error>> {
    for path in ["notes/legacy.tsc", "notes/labels.tsc"] {
        let mut bytes = example(path)?;
        for (border, code, background) in [
            (TextBorder::Dotted, 2_u32, Some(0x0000_0000)),
            (TextBorder::Solid, 1, Some(0x0024_68ac)),
            (TextBorder::Solid, 1, None),
            (TextBorder::Dotted, 2, None),
            (TextBorder::None, 0, Some(0x00ab_cdef)),
        ] {
            let mut sheet = Sheet::holding(decode(&bytes)?);
            let original = &sheet.document().notes()[0];
            let mut settings = original.text_appearance();
            settings.border = border;
            settings.background = background;
            sheet.replace_styled_text(
                original.id,
                original.text.clone(),
                original.text_format,
                settings.clone(),
            )?;
            let changed = checked::encode(sheet.document())?.0;
            let reopened = decode(&changed)?;
            let note = &reopened.notes()[0];
            assert_eq!(note.text_appearance(), settings);
            let raw = decode_container(&changed)?
                .records
                .into_iter()
                .find(|r| r.tag == texts::TAG)
                .ok_or("Missing saved text")?
                .data;
            let start = raw
                .windows(8)
                .position(|bytes| bytes == b"\x07Symbol\0")
                .ok_or("Missing symbol font")?
                + 8;
            assert_eq!(
                &raw[start..start + 4],
                &u32::from(background.is_some()).to_le_bytes()
            );
            if let Some(color) = background {
                assert_eq!(&raw[start + 4..start + 8], &color.to_le_bytes());
            }
            assert_eq!(&raw[start + 8..start + 12], &code.to_le_bytes());
            sheet.undo();
            assert_eq!(checked::encode(sheet.document())?.0, bytes);
            bytes = changed;
        }
    }
    Ok(())
}

#[test]
fn native_text_popup_and_font_use_the_dialog_order_and_keep_the_same_identity()
-> Result<(), Box<dyn std::error::Error>> {
    let mut sheet = Sheet::holding(decode(&circuit(&record(0xff, 0, &[]), false))?);
    let mut style = TextAppearance::native_default();
    style.popup = true;
    let p = style.properties.as_mut().ok_or("Missing properties")?;
    p.font_family = "Café Sans".into();
    p.font_size = 24;
    p.font_color = 0x0011_3355;
    p.font_style = 13;
    p.ratios = [73, 42, 61, 20, 33, 54];
    sheet.write_styled_text(
        "Ω = 5".into(),
        Point::new(-1, 0),
        TextFormat::Plain,
        true,
        style.clone(),
    )?;
    let saved = checked::encode(sheet.document())?.0;
    let original = &decode_container(&saved)?.records[0].data;
    let start = original
        .windows(8)
        .position(|bytes| bytes == b"\x07Symbol\0")
        .ok_or("Missing symbol font")?;
    assert_eq!(original[start - 1], 3);
    for (index, ratio) in [0.42_f64, 0.2, 0.73, 0.61, 0.33, 0.54]
        .into_iter()
        .enumerate()
    {
        let at = start + 24 + index * 8;
        assert_eq!(&original[at..at + 8], &ratio.to_le_bytes());
    }
    let mut loaded = Sheet::holding(decode(&saved)?);
    let note = &loaded.document().notes()[0];
    assert!(note.is_editable_text() && note.supports_popup_text());
    assert_eq!(note.text_appearance(), style);
    let id = note.id;
    style.popup = false;
    loaded.replace_styled_text(id, "Change\nΔ".into(), TextFormat::Plain, style.clone())?;
    let changed = checked::encode(loaded.document())?.0;
    assert_eq!(decode(&changed)?.notes()[0].text_appearance(), style);
    let edited = &decode_container(&changed)?.records[0].data;
    assert_eq!(
        &original[start..],
        &edited[edited.len() - (original.len() - start)..]
    );
    loaded.undo();
    assert_eq!(checked::encode(loaded.document())?.0, saved);
    Ok(())
}

#[test]
fn native_text_legacy_popup_and_invalid_font_fail_atomically()
-> Result<(), Box<dyn std::error::Error>> {
    let original = example("notes/legacy.tsc")?;
    let mut sheet = Sheet::holding(decode(&original)?);
    let note = sheet.document().notes()[0].clone();
    assert!(!note.supports_popup_text());
    let mut style = note.text_appearance();
    style.popup = true;
    assert!(
        sheet
            .replace_styled_text(note.id, "Changed".into(), TextFormat::Plain, style.clone())
            .is_err_and(|e| e.to_string().contains("popup"))
    );
    style.popup = false;
    style
        .properties
        .as_mut()
        .ok_or("Missing properties")?
        .font_family = "宋体".into();
    assert!(
        sheet
            .replace_styled_text(note.id, "Changed".into(), TextFormat::Plain, style.clone())
            .is_err_and(|e| e.to_string().contains("1252"))
    );
    assert!(!sheet.can_undo());
    assert_eq!(checked::encode(sheet.document())?.0, original);
    style
        .properties
        .as_mut()
        .ok_or("Missing properties")?
        .font_family = "Serif".into();
    sheet.replace_styled_text(note.id, "Gain Ω".into(), TextFormat::Plain, style.clone())?;
    let saved = checked::encode(sheet.document())?.0;
    let restored = decode(&saved)?;
    assert_eq!(restored.notes()[0].text_appearance(), style);
    assert_eq!(restored.notes()[0].text, "Gain Ω");
    Ok(())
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

#[test]
fn native_parameter_text_refresh_preserves_local_overrides_style_and_unrelated_source()
-> Result<(), Box<dyn std::error::Error>> {
    use crate::global_parameters::{GlobalParameterRow, parameter_display_lines};
    use crate::schematic_document::ParameterTextAction;
    use crate::schematic_file::encode_container;
    let mut container = decode_container(&example("notes/links.tsc")?)?;
    let template = container
        .records
        .iter()
        .find(|r| r.tag == 0x106)
        .ok_or("note")?;
    // Author the revision 0x60 paragraphs independently of the mode-2 writer.
    let make = |lines: &[(&str, i32)]| -> Result<_, Box<dyn std::error::Error>> {
        let mut record = template.clone();
        let data = &mut record.data;
        let end = 80 + 2 * usize::try_from(u32::from_le_bytes(data[72..76].try_into()?))?;
        let mut body = u32::try_from(lines.len())?.to_le_bytes().to_vec();
        for &(line, attribute) in lines {
            body.extend(u32::try_from(line.encode_utf16().count())?.to_le_bytes());
            body.extend(line.encode_utf16().flat_map(u16::to_le_bytes));
            body.extend(attribute.to_le_bytes());
        }
        body.push(2);
        data.splice(68..=end, body);
        Ok(record)
    };
    let config = "@ Configuration beginBias=3,Trim,.@ Configuration end";
    let annotation = make(&[("Supply=5", 7), (config, 12)])?;
    let source = make(&[(".PARAM Bias=0.1", 8)])?;
    let ordinary = template.clone();
    let at = container
        .records
        .iter()
        .position(|r| r.tag == 0x106)
        .unwrap();
    container.records.insert(at, source.clone());
    container.records.insert(at, annotation);
    let mut sheet = Sheet::holding(decode(&encode_container(&container)?)?);
    let note = sheet
        .document()
        .notes()
        .iter()
        .find(|n| n.is_parameter_text())
        .unwrap();
    let id = note.id;
    let original = note.native_text.clone().unwrap();
    assert_eq!(parameter_display_lines(&note.text), ["Supply=5"]);
    // Some macro bodies display parameters with no local definitions.
    assert!(sheet.document().global_parameters().rows.is_empty());
    assert_eq!(
        checked::encode(sheet.document())?.0,
        encode_container(&container)?
    );
    let mut rows = vec![
        GlobalParameterRow::new("Load", "1k", true),
        GlobalParameterRow::new("Supply", "12", true),
        GlobalParameterRow::new("Bias", "Supply/2", true),
        GlobalParameterRow::new("Trim", "1", true),
    ];
    let accept = |attached| ParameterTextAction::Accept {
        attached,
        minimum_aggregate_mode: false,
    };
    sheet.edit_global_parameters(&rows, vec![], accept(None), &[])?;
    let bytes = checked::encode(sheet.document())?.0;
    let doc = decode(&bytes)?;
    let note = doc.notes().iter().find(|n| n.is_parameter_text()).unwrap();
    assert_eq!(note.text, format!("Load=1k\nSupply=12\n{config}"));
    let mut expected = original;
    expected.line_attributes = vec![0, 7, 12];
    assert_eq!(note.native_text.as_ref(), Some(&expected));
    let after = decode_container(&bytes)?;
    assert!(after.records.contains(&ordinary));
    assert!(after.records.contains(&source));
    rows[2].set_visible(false);
    sheet.edit_global_parameters(&rows, vec![], accept(Some(id)), &[])?;
    let doc = decode(&checked::encode(sheet.document())?.0)?;
    let note = doc.notes().iter().find(|n| n.is_parameter_text()).unwrap();
    assert_eq!(
        note.text,
        "Load=1k\nSupply=12\nTrim=1\n@ Configuration beginBias=3,.@ Configuration end"
    );
    assert_eq!(doc.global_parameters().rows[2].value, "Supply/2");
    let mut reopened = Sheet::holding(doc);
    reopened.set_global_parameters(crate::global_parameters::GlobalParameters::default());
    assert!(matches!(
        checked::encode(reopened.document()),
        Err(Error::NativeGlobalParametersUnsupported)
    ));
    Ok(())
}
