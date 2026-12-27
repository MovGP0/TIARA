use super::{SpeakerChannel, TAG};
use crate::schematic_document::{Point, Rotation, Sheet};
use crate::schematic_file::{
    Error, NativeRecord, checked, component_label, decode_container, decode_with_symbols,
    encode_container, new_document, place_stock, supports_component_value,
};
use crate::symbol_library::SymbolLibrary;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn record(bytes: &[u8]) -> Result<NativeRecord, Error> {
    decode_container(bytes)?
        .records
        .into_iter()
        .find(|r| r.tag == TAG)
        .ok_or(Error::NativeWriteUnsupported)
}

#[test]
fn speaker_stock_is_an_eight_ohm_load_with_audio_off_until_enabled() -> TestResult {
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(new_document()?);
    let at = Point::new(8, 8);
    let id = place_stock(&mut sheet, &mut symbols, "Speaker", at, "")?;
    assert_eq!(sheet.document().native_component_class(id), Some(0x023d));
    assert!(supports_component_value(0x023d));
    assert_eq!(sheet.part_called("SP1"), Some(id));
    let part = &sheet.document().parts()[0];
    assert_eq!(part.value, "8");
    assert_eq!(part.native_speaker_channel(), Some(None));
    assert_eq!(part.pin_places(), [("+", at), ("-", at.moved(0, 5))]);
    assert!(crate::spice_netlist::speaker_outputs(sheet.document())?.is_empty());
    let bytes = checked::encode(sheet.document())?.0;
    let original = record(&bytes)?;
    assert_eq!(original.version, 0x47);
    assert!(
        original
            .data
            .ends_with(&[&8.0_f64.to_le_bytes()[..], b"\x02\0\x38\0\0\0"].concat())
    );
    let second = place_stock(
        &mut sheet,
        &mut symbols,
        "Loud-speaker",
        at.moved(8, 0),
        "16",
    )?;
    assert_eq!(sheet.part_called("SP2"), Some(second));
    assert_eq!(sheet.document().parts()[1].value, "16");
    Ok(())
}

#[test]
fn speaker_channel_is_undoable_and_saved_even_when_only_routing_changed() -> TestResult {
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(new_document()?);
    let at = Point::new(12, 12);
    place_stock(&mut sheet, &mut symbols, "Speaker", at, "8")?;
    let mut bytes = checked::encode(sheet.document())?.0;
    for (channel, state) in [
        (Some(SpeakerChannel::Mono), 1),
        (Some(SpeakerChannel::Left), 2),
        (Some(SpeakerChannel::Right), 3),
        (None, 0),
    ] {
        let mut sheet = Sheet::holding(decode_with_symbols(&bytes, Some(&mut symbols))?);
        let id = sheet.document().parts()[0].id;
        let old = sheet.document().parts()[0].native_speaker_channel();
        assert!(sheet.set_speaker_properties(id, "SP1".into(), "8".into(), channel)?);
        assert!(sheet.is_modified());
        sheet.undo();
        assert!(!sheet.is_modified());
        assert_eq!(sheet.document().parts()[0].native_speaker_channel(), old);
        sheet.redo();
        assert!(sheet.is_modified());
        let mut expected = record(&bytes)?.data;
        *expected.last_mut().ok_or("missing I/O state")? = state;
        bytes = checked::encode(sheet.document())?.0;
        assert_eq!(record(&bytes)?.data, expected);
        let reopened = decode_with_symbols(&bytes, Some(&mut symbols))?;
        assert_eq!(reopened.parts()[0].native_speaker_channel(), Some(channel));
    }
    Ok(())
}

#[test]
fn speaker_resistance_label_and_pose_survive_each_stock_and_template_save() -> TestResult {
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(new_document()?);
    let at = Point::new(11, 12);
    let id = place_stock(&mut sheet, &mut symbols, "Speaker", at, "")?;
    let left = Some(SpeakerChannel::Left);
    sheet.set_speaker_properties(id, "SP5".into(), "16".into(), left)?;
    sheet.undo();
    assert_eq!(sheet.document().parts()[0].value, "8");
    assert_eq!(
        sheet.document().parts()[0].native_speaker_channel(),
        Some(None)
    );
    assert_eq!(sheet.part_called("SP1"), Some(id));
    sheet.redo();
    for mirrored in [false, true] {
        for (rotation, (x, y)) in Rotation::ALL
            .into_iter()
            .zip([(0, 5), (-5, 0), (0, -5), (5, 0)])
        {
            let bytes = checked::encode(sheet.document())?.0;
            let reopened = decode_with_symbols(&bytes, Some(&mut symbols))?;
            let part = &reopened.parts()[0];
            assert_eq!(part.mirrored, mirrored);
            assert_eq!(part.rotation, rotation);
            assert_eq!(part.pin_places(), [("+", at), ("-", at.moved(x, y))]);
            assert_eq!(part.native_speaker_channel(), Some(left));
            assert_eq!(part.label, "SP5");
            assert_eq!(
                part.value,
                if !mirrored && rotation == Rotation::None {
                    "16"
                } else {
                    "4.5"
                }
            );
            let id = part.id;
            sheet = Sheet::holding(reopened);
            assert!(sheet.set_properties(id, "SP5".into(), "4.5".into()));
            sheet.select(id, false);
            sheet.rotate_selection(true);
        }
        sheet.mirror_selection();
    }
    Ok(())
}

#[test]
fn speaker_rejects_bad_loads_and_unverified_trailers_before_edits() -> TestResult {
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(new_document()?);
    let at = Point::new(3, 5);
    for value in ["0", "-8", "NaN", "inf", "unknown", " "] {
        assert!(place_stock(&mut sheet, &mut symbols, "Speaker", at, value).is_err());
    }
    assert!(sheet.document().parts().is_empty());
    place_stock(&mut sheet, &mut symbols, "Speaker", at, "8")?;
    let channel = Some(SpeakerChannel::Right);
    let bytes = checked::encode(sheet.document())?.0;
    let mut sheet = Sheet::holding(decode_with_symbols(&bytes, Some(&mut symbols))?);
    let id = sheet.document().parts()[0].id;
    for value in ["", "-1", "0", "Inf", "bad"] {
        assert!(
            sheet
                .set_speaker_properties(id, "SP2".into(), value.into(), channel)
                .is_err()
        );
        assert!(!sheet.set_properties(id, "SP2".into(), value.into()));
    }
    assert!(!sheet.is_modified());
    let mut container = decode_container(&checked::encode(sheet.document())?.0)?;
    let raw = container
        .records
        .iter_mut()
        .find(|r| r.tag == TAG)
        .ok_or("speaker")?;
    *raw.data.last_mut().ok_or("channel")? = 4;
    let bad = encode_container(&container)?;
    let mut sheet = Sheet::holding(decode_with_symbols(&bad, Some(&mut symbols))?);
    let part = &sheet.document().parts()[0];
    let id = part.id;
    assert_eq!(part.native_speaker_channel(), None);
    assert!(
        sheet
            .set_speaker_properties(id, "SP2".into(), "4".into(), channel)
            .is_err()
    );
    assert!(!sheet.set_properties(id, "SP2".into(), "4".into()));
    assert_eq!(checked::encode(sheet.document())?.0, bad);
    Ok(())
}

#[test]
fn speaker_legacy_numeric_record_keeps_both_property_flags_and_revision() -> TestResult {
    let mut symbols = SymbolLibrary::at(None);
    let mut sheet = Sheet::holding(new_document()?);
    place_stock(&mut sheet, &mut symbols, "Speaker", Point::new(6, 6), "")?;
    let mut container = decode_container(&checked::encode(sheet.document())?.0)?;
    let raw = container
        .records
        .iter_mut()
        .find(|r| r.tag == TAG)
        .ok_or("speaker")?;
    let (_, start) = component_label(raw.version, &raw.data).ok_or("caption")?;
    let at = super::nominal_offset(raw.version, &raw.data[start..]).ok_or("nominal")?;
    // 0x42 has a counted ANSI label and no reserved byte, activity metadata
    // or expression string. Preserve its distinct property flags verbatim.
    let mut data = raw.data[..9].to_vec();
    data.extend(b"\x04SP1\0");
    data.extend(&raw.data[start..start + at - 7]);
    data.push(0);
    data.extend(8.0_f64.to_le_bytes());
    data.extend([1, 2]);
    raw.version = 0x42;
    raw.data.clone_from(&data);
    let mut sheet = Sheet::holding(decode_with_symbols(
        &encode_container(&container)?,
        Some(&mut symbols),
    )?);
    let part = &sheet.document().parts()[0];
    assert_eq!(
        part.native_speaker_channel(),
        Some(Some(SpeakerChannel::Left))
    );
    sheet.set_speaker_properties(
        part.id,
        "SP1".into(),
        "32".into(),
        Some(SpeakerChannel::Right),
    )?;
    let saved = record(&checked::encode(sheet.document())?.0)?;
    assert_eq!(saved.version, 0x42);
    data.truncate(data.len() - 10);
    data.extend(32.0_f64.to_le_bytes());
    data.extend([1, 3]);
    assert_eq!(saved.data, data);
    Ok(())
}
