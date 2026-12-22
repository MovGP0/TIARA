use super::{circuit, component, embedded_circuit, macro_component, named_wire, record};
use crate::schematic_document::{NoteKind, PasteLabels, Point, ShapeKind, Sheet, WireKind};
use crate::schematic_file::{
    self, EmbeddedPicture, Error, WIRE_RECORD_TAG, checked, decode_clipboard,
    decode_embedded_container, encode_clipboard, read_i16,
};

// Recovered group descriptor with no model or parameter entries. The bytes are
// authored for these tests and are independent of the production encoder.
pub(super) fn stream(objects: &[u8]) -> Vec<u8> {
    let mut bytes = b"OBSS\x1a\x01\0\0\0\0\0".to_vec();
    let descriptor = b"\x0a$Circuit$\0\0\0\xff\xff\0\0\0\0\0\0\0\0\0\0\0\0\0\0\xf0\xbf\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    assert_eq!(descriptor.len(), 49);
    bytes.extend(record(0x0200, 0x18, descriptor));
    bytes.extend_from_slice(objects);
    bytes.extend(record(0xff, 0, &[]));
    bytes
}

#[test]
fn tsc_clipboard_pads_the_allocation_and_pastes_precise_native_wires()
-> Result<(), Box<dyn std::error::Error>> {
    let wire = named_wire(0x17, &[(1, 0), (33, 0), (33, 16)], b"OUT", true);
    let original = stream(&wire);
    let mut padded = original.clone();
    padded.extend([0xfa; 7]);
    assert!(decode_embedded_container(&padded).is_err());

    let selection = decode_clipboard(&padded, None)?;
    assert_eq!(encode_clipboard(&selection)?, original);
    assert_eq!(selection.anchor(), Point::new(0, 0));
    let [first, second] = selection.document().wires() else {
        return Err("Expected two projected wire segments".into());
    };
    assert_eq!(first.identifier, second.identifier);
    assert_eq!(
        first.identifier.as_ref().map(|id| id.name.as_str()),
        Some("OUT")
    );

    let blank = schematic_file::decode(&circuit(&record(0xff, 0, &[]), false))?;
    let mut target = Sheet::holding(blank);
    target.set_clipboard(selection);
    target.paste_selection_with_labels(Point::new(-1, 3), PasteLabels::Preserve)?;
    let stored = schematic_file::decode_container(&checked::encode(target.document())?.0)?;
    let wires: Vec<_> = stored
        .records
        .iter()
        .filter(|record| record.tag == WIRE_RECORD_TAG)
        .collect();
    assert_eq!(wires.len(), 1);
    assert_eq!(read_i16(&wires[0].data, 8), Some(3));
    assert_eq!(read_i16(&wires[0].data, 10), Some(-7));
    assert_eq!(read_i16(&wires[0].data, 14), Some(25));
    assert_eq!(read_i16(&wires[0].data, 20), Some(40));
    target.undo();
    assert!(target.document().is_empty());
    Ok(())
}

#[test]
fn tsc_clipboard_encodes_a_branch_at_an_interior_polyline_vertex()
-> Result<(), Box<dyn std::error::Error>> {
    let mut objects = named_wire(0x17, &[(8, 8), (24, 8), (24, 32)], b"OUT", true);
    objects.extend(record(0xff, 0, &[]));
    let mut sheet = Sheet::holding(schematic_file::decode(&circuit(&objects, false))?);
    sheet.draw_wire(Point::new(3, 1), Point::new(5, 1), WireKind::Wire);
    sheet.select_all();
    sheet.capture_selection()?;

    let encoded = encode_clipboard(sheet.clipboard())?;
    let container = decode_embedded_container(&encoded)?;
    let wires: Vec<_> = container
        .records
        .iter()
        .filter(|record| record.tag == WIRE_RECORD_TAG)
        .collect();
    assert_eq!(wires.len(), 3);
    assert!(wires.iter().all(|wire| read_i16(&wire.data, 8) == Some(2)));
    let decoded = decode_clipboard(&encoded, None)?;
    let nets = crate::netlist::wire_nets(decoded.document().wires());
    assert_eq!(nets.len(), 1);
    for point in [Point::new(1, 1), Point::new(3, 4), Point::new(5, 1)] {
        assert!(nets[0].holds(point));
    }
    Ok(())
}

#[test]
fn tsc_clipboard_writes_the_group_descriptor_and_supported_mixed_selection()
-> Result<(), Box<dyn std::error::Error>> {
    let mut source = Sheet::default();
    source.place("R", Point::new(2, 3));
    source.draw_wire(Point::new(2, 3), Point::new(6, 3), WireKind::Wire);
    source.place_analysis_marker(NoteKind::Output, Point::new(6, 3), Point::new(6, 0));
    let image = EmbeddedPicture::from_gif(b"GIF89a\x01\0\x01\0")?;
    source.load_picture([16, 5], image.clone());
    source.select_all();
    source.capture_selection()?;

    let encoded = encode_clipboard(source.clipboard())?;
    let header = stream(&[]);
    assert_eq!(encoded.get(..68), header.get(..68));
    let container = decode_embedded_container(&encoded)?;
    let tags: Vec<_> = container.records.iter().map(|record| record.tag).collect();
    assert_eq!(tags, [0x0200, 0x020a, 0x0100, 0x0102, 0x0107, 0xff]);
    let clip = decode_clipboard(&encoded, None)?;
    assert_eq!(encode_clipboard(&clip)?, encoded);
    let mut target = Sheet::default();
    target.set_clipboard(clip);
    target.paste_selection_with_labels(Point::new(10, -5), PasteLabels::Preserve)?;
    let document = target.document();
    assert_eq!(document.parts()[0].label, "R1");
    assert_eq!(document.parts()[0].at, document.wires()[0].from);
    assert_eq!(document.wires()[0].to, document.notes()[0].at);
    assert_eq!(
        document.notes()[0]
            .marker
            .ok_or("Missing marker")?
            .reference,
        Point::new(16, -5)
    );
    assert_eq!(document.pictures()[0].native_anchor(), [96, -35]);
    assert_eq!(document.pictures()[0].image(), &image);
    Ok(())
}

#[test]
fn tsc_clipboard_preserves_a_native_macro_body_across_destination_save()
-> Result<(), Box<dyn std::error::Error>> {
    let body = embedded_circuit(&component());
    let mut objects = macro_component("U1", &body);
    objects.extend(record(0xff, 0, &[]));
    let source = schematic_file::decode(&circuit(&objects, false))?;
    let mut sheet = Sheet::holding(source);
    sheet.select_all();
    sheet.capture_selection()?;
    let encoded = encode_clipboard(sheet.clipboard())?;
    let imported = decode_clipboard(&encoded, None)?;

    let blank = schematic_file::decode(&circuit(&record(0xff, 0, &[]), false))?;
    let mut target = Sheet::holding(blank);
    target.set_clipboard(imported);
    target.paste_selection_with_labels(Point::new(1, 1), PasteLabels::Preserve)?;
    let saved = schematic_file::decode(&checked::encode(target.document())?.0)?;
    let instance = saved.parts().first().ok_or("Missing macro instance")?;
    assert_eq!(instance.label, "U1");
    assert_eq!(saved.native_component_class(instance.id), Some(0x023a));
    let body = saved.macro_body(instance.id).ok_or("Missing macro body")?;
    assert_eq!(body.parts()[0].label, "R7");
    assert_eq!(body.parts()[0].at, Point::new(4, 5));
    Ok(())
}

#[test]
fn tsc_clipboard_refuses_incomplete_or_unsupported_selections() {
    assert!(matches!(
        decode_clipboard(&stream(&[]), None),
        Err(Error::Corrupt(_))
    ));
    let mut records = named_wire(0x17, &[(0, 0), (16, 0)], b"OUT", false);
    let complete = stream(&records);
    assert!(decode_clipboard(&complete[..complete.len() - 3], None).is_err());
    assert!(decode_clipboard(&complete[..complete.len() - 8], None).is_err());
    let wrong_frame = circuit(&records, false);
    assert!(matches!(
        decode_clipboard(&wrong_frame, None),
        Err(Error::NotACircuit)
    ));

    records.extend(record(0x0106, 0x102, &[0; 32]));
    assert!(matches!(
        decode_clipboard(&stream(&records), None),
        Err(Error::UnsupportedClipboardRecord(0x0106, 0x102))
    ));
    let collapsed = named_wire(0x17, &[(0, 0), (3, 0)], b"OUT", false);
    assert!(matches!(
        decode_clipboard(&stream(&collapsed), None),
        Err(Error::UnsupportedClipboardRecord(0x0100, 0x17))
    ));

    let mut source = Sheet::default();
    source.place("R", Point::new(0, 0));
    source.draw_shape(ShapeKind::Rectangle, Point::new(2, 2), Point::new(6, 6));
    source.select_all();
    source.capture_selection().unwrap();
    assert!(matches!(
        encode_clipboard(source.clipboard()),
        Err(Error::UnsupportedClipboardSelection)
    ));
    assert_eq!(source.clipboard().document().parts().len(), 1);
    assert_eq!(source.clipboard().document().shapes().len(), 1);
}
