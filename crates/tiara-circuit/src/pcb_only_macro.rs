//! PCB-only schematic macros. The DDB device is the visible symbol. Its
//! terminals become individual unconnected macro ports on an internal sheet.

use std::collections::BTreeSet;

use tiara_format_ddb::{Device, Element, Library, Primitive, Record};
use tiara_obss::{END_TAG, VERSION_TAG};

use super::{NativeContainer, NativeRecord, encode_obss_string, header, stock};

const SCHEMATIC_MACRO: u16 = 0x0108;
const REVISION: u16 = 0x17;
use crate::stock_components::MACRO_PIN_TAG as MACRO_PIN;
const DDB_PIN: u32 = 100;
const MAX_SHAPE_BYTES: usize = 16 * 1024 * 1024;

/// Encode an uncompressed native Schematics Macro (.TSM) with a self-contained
/// shape and an independent port for each ordinary, named connector contact.
///
/// # Errors
/// Returns an error for an invalid component name, an unsupported DDB layout,
/// ambiguous contacts or a port arrangement outside native coordinate limits.
pub fn encode(name: &str, version: u16, device: &Device) -> Result<Vec<u8>, String> {
    if !valid_text(name)
        || name.contains(['\\', '/', '?', '*', ':', '"', '<', '>', '|', ','])
        || name.ends_with('.')
    {
        return Err("Invalid PCB component name. Use a simple ASCII file name.".into());
    }
    let shape = std::str::from_utf8(device.name.text())
        .ok()
        .filter(|text| valid_text(text))
        .ok_or("The DDB shape needs an unambiguous ASCII name.")?;
    if !(0x100..=0x105).contains(&version) {
        return Err(format!("Unsupported DDB shape revision 0x{version:04X}."));
    }
    let circuit = port_circuit(device)?;
    let drawing = device.encode(version).map_err(|why| why.to_string())?;
    if drawing.len() > MAX_SHAPE_BYTES {
        return Err("The embedded DDB shape exceeds 16 MiB.".into());
    }

    // FUN_01769700 writes the common macro fields. The wizard embeds the
    // drawing itself, with no external source path or parameter assignments.
    let mut data = encode_obss_string(name);
    data.extend(encode_obss_string(shape));
    data.extend([0; 12]); // Three empty length-prefixed fields.
    data.extend([1, 1]); // Constructor defaults for a schematic macro.
    data.extend(version.to_le_bytes());
    data.extend(drawing);
    data.extend(encode_obss_string(""));
    data.extend([0; 16]); // Two unset timestamps.
    data.push(0);
    data.extend(0_u32.to_le_bytes()); // Empty UTF-16 metadata since revision 0x17.
    // FUN_0176BEC0 appends a length-delimited bare OBSS circuit and flags.
    data.extend(
        u32::try_from(circuit.len())
            .map_err(|_| "Macro circuit too large.")?
            .to_le_bytes(),
    );
    data.extend(circuit);
    data.push(0);

    let mut fields = Vec::new();
    for field in ["Schematics Macro", "V1.00", "", "", "TIARA", ""] {
        fields.extend(encode_obss_string(field));
    }
    fields.extend(0_u32.to_le_bytes());
    // Reuse the OBSS framing of the device library, including the end record.
    Library {
        records: vec![
            Record::Other {
                tag: VERSION_TAG,
                sub: 0,
                data: fields,
            },
            Record::Other {
                tag: SCHEMATIC_MACRO,
                sub: REVISION,
                data,
            },
        ],
        ..Library::default()
    }
    .encode()
    .map_err(|why| why.to_string())
}

fn valid_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 254
        && value.trim() == value
        && value.is_ascii()
        && !value.chars().any(char::is_control)
}

struct Contact<'a> {
    name: &'a str,
    side: usize,
    x: i16,
    y: i16,
}

fn contact(pin: &Primitive) -> Result<Contact<'_>, String> {
    let bytes = &pin.body;
    if pin.kind != DDB_PIN
        || !matches!(
            (pin.version, bytes.len()),
            (0x103 | 0x104, 42) | (0x105, 46)
        )
    {
        return Err("The DDB contact list contains unsupported pin data.".into());
    }
    let count = usize::from(bytes[0]);
    let name = bytes[1..17]
        .get(..count)
        .and_then(|raw| std::str::from_utf8(raw).ok())
        .filter(|text| valid_text(text))
        .ok_or("DDB contacts need distinct, nonempty ASCII pin names.")?;
    let x = i16::from_le_bytes([bytes[21], bytes[22]]);
    let y = i16::from_le_bytes([bytes[23], bytes[24]]);
    if [x, y]
        .iter()
        .any(|&v| v == i16::MIN + 1 || v % crate::ddb_device::UNITS_PER_SQUARE != 0)
    {
        return Err(format!("DDB pin '{name}' is hidden or off grid."));
    }
    // FUN_019a3a90 uses bit 2 to request a different port class. Never
    // substitute a plain electrical contact for such a terminal.
    if bytes[19] & 0x0f != 0 || bytes[20] > 3 {
        return Err(format!(
            "DDB pin '{name}' is not an ordinary connector contact."
        ));
    }
    Ok(Contact {
        name,
        side: usize::from(bytes[20]),
        x,
        y,
    })
}

fn contacts(element: &Element) -> Result<Vec<Contact<'_>>, String> {
    // The native wizard walks only the first primitive list for pins.
    let [pins, artwork] = &element.drawing;
    if pins.is_empty() || artwork.iter().any(|p| p.kind == DDB_PIN) {
        return Err("The shape needs one explicit DDB contact list.".into());
    }
    if pins.len() > i16::MAX as usize {
        return Err("Too many DDB contacts.".into());
    }
    let mut names = BTreeSet::new();
    let mut points = BTreeSet::new();
    pins.iter()
        .map(|pin| {
            let c = contact(pin)?;
            if !names.insert(c.name.to_ascii_lowercase()) || !points.insert((c.x, c.y)) {
                return Err(format!(
                    "Ambiguous DDB contact '{}': duplicate name or position.",
                    c.name
                ));
            }
            Ok(c)
        })
        .collect()
}

fn port_circuit(device: &Device) -> Result<Vec<u8>, String> {
    let (base, variants) = device
        .elements
        .split_first()
        .ok_or("The DDB shape has no elements.")?;
    if base.count != 0 {
        return Err("Expected the unrotated base DDB shape first.".into());
    }
    let pins = contacts(base)?;
    let mut styles = BTreeSet::from([base.count]);
    for variant in variants {
        if !styles.insert(variant.count)
            || !contacts(variant)?
                .iter()
                .map(|p| p.name)
                .eq(pins.iter().map(|p| p.name))
        {
            return Err("The DDB variants do not share one verified contact order.".into());
        }
    }

    // The subcircuit is laid out separately from the shape. FUN_019a3a90
    // sorts by compass direction, retaining the original order on each side.
    let mut sides = [const { Vec::new() }; 4];
    for pin in pins {
        sides[pin.side].push(pin.name);
    }
    let far = |a: usize, b: usize| {
        let span = sides[a].len().max(sides[b].len());
        i16::try_from(96 + 16 * span).map_err(|_| "Too many macro pins on one side.")
    };
    let east = far(1, 3)?;
    let south = far(0, 2)?;
    let mut records = vec![header::empty_circuit()];
    for side in [2, 1, 3, 0] {
        for (index, label) in sides[side].iter().enumerate() {
            let at = i16::try_from(88 + 16 * index).map_err(|_| "Macro pin position overflow.")?;
            let (x, y, direction) = match side {
                2 => (east, at, 0),
                1 => (at, 80, 1),
                3 => (at, south, 3),
                _ => (80, at, 2),
            };
            let mut data = vec![0; 13];
            data[..2].copy_from_slice(&x.to_le_bytes());
            data[2..4].copy_from_slice(&y.to_le_bytes());
            super::replace_component_label(stock::VERSION, &mut data, label)
                .map_err(|why| why.to_string())?;
            data.extend([direction, 0, 1, 0, 0, 0]);
            data.extend(encode_obss_string(&format!(
                "T_TIARA_{:016X}",
                records.len()
            )));
            data.extend(encode_obss_string(""));
            stock::append_component_metadata(&mut data, u8::MAX);
            records.push(NativeRecord {
                tag: MACRO_PIN,
                version: stock::VERSION,
                data,
            });
        }
    }
    records.push(NativeRecord {
        tag: END_TAG,
        version: 0,
        data: Vec::new(),
    });
    tiara_format_tsc::encode(&NativeContainer::new(None, records)).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tiara_format_ddb::ShortString;
    use tiara_obss::{Container, read_string};

    type Test = Result<(), Box<dyn std::error::Error>>;

    fn pin(name: &str, facing: u8, x: i16, y: i16) -> Primitive {
        let mut body = vec![0; 46];
        body[0] = u8::try_from(name.len()).unwrap_or_default();
        body[1..=name.len()].copy_from_slice(name.as_bytes());
        body[19] = 0x20;
        body[20] = facing;
        body[21..23].copy_from_slice(&x.to_le_bytes());
        body[23..25].copy_from_slice(&y.to_le_bytes());
        Primitive {
            kind: 100,
            version: 0x105,
            body,
        }
    }

    fn connector() -> Result<Device, tiara_obss::Error> {
        Ok(Device {
            kind: 3,
            flags: 1,
            extra: Some(0),
            name: ShortString::from_text("Header2")?,
            label: ShortString::from_text("J")?,
            elements: vec![Element {
                drawing: [vec![pin("A", 0, -8, 0), pin("B", 2, 8, 0)], vec![]],
                ..Element::default()
            }],
            ..Device::default()
        })
    }

    #[test]
    fn native_macro_has_independently_readable_shape_and_port_sheet() -> Test {
        let device = connector()?;
        let mut source = Container::open(Cursor::new(encode("Socket", 0x105, &device)?))?;
        let description = source.description()?.ok_or("missing macro descriptor")?;
        assert_eq!(&description[..2], ["Schematics Macro", "V1.00"]);
        let record = source.find(0x108)?.ok_or("missing schematic macro")?;
        assert_eq!(record.sub, 0x17);
        let data = source.read(record)?;
        let mut at = 0;
        assert_eq!(read_string(&data, &mut at)?, "Socket");
        assert_eq!(read_string(&data, &mut at)?, "Header2");
        assert_eq!(&data[at..at + 12], &[0; 12]);
        assert_eq!(&data[at + 12..at + 16], &[1, 1, 5, 1]);
        at += 16;
        let (shape, used) = tiara_format_ddb::read_device_prefix(&data[at..], 0x105, 0)?;
        assert_eq!(shape, device);
        at += used;
        assert_eq!(read_string(&data, &mut at)?, "");
        at += 16 + 1 + 4;
        let range = tiara_format_tsc::embedded_range(&data)?.ok_or("missing port sheet")?;
        assert_eq!(range, at + 4..data.len() - 1);
        assert_eq!(data.last(), Some(&0));
        let inner = tiara_format_tsc::decode_embedded(&data[range])?;
        let sheet = super::super::decode_records_at_depth(&inner.records, 0, None)?;
        assert_eq!(sheet.parts().len(), 2);
        assert!(sheet.wires().is_empty());
        assert_eq!(
            inner.records.iter().map(|r| r.tag).collect::<Vec<_>>(),
            [0x200, 0x23b, 0x23b, 0xff]
        );
        assert_eq!(sheet.parts()[0].label, "B");
        assert_eq!(sheet.parts()[1].label, "A");
        Ok(())
    }

    #[test]
    fn macro_port_positions_follow_side_counts_and_preserve_contact_names() -> Test {
        let mut device = connector()?;
        device.elements[0].drawing[0].extend([
            pin("C", 1, 0, -8),
            pin("D", 3, 0, 8),
            pin("E", 2, 8, 8),
        ]);
        let sheet = tiara_format_tsc::decode_embedded(&port_circuit(&device)?)?;
        for (port, (label, x, y, direction)) in sheet.records[1..6].iter().zip([
            ("B", 112, 88, 0),
            ("E", 112, 104, 0),
            ("C", 88, 80, 1),
            ("D", 88, 128, 3),
            ("A", 80, 88, 2),
        ]) {
            let (name, body) = super::super::component_label(port.version, &port.data)
                .ok_or("missing port label")?;
            assert_eq!(name, label);
            assert_eq!(&port.data[..4], &[x, 0, y, 0]);
            assert_eq!(&port.data[body..body + 6], &[direction, 0, 1, 0, 0, 0]);
            assert_eq!(port.data.len() - body, 93);
        }
        Ok(())
    }

    #[test]
    fn does_not_convert_unknown_hidden_or_ambiguous_connections() -> Test {
        for bad in [
            pin("a", 2, 8, 0),
            pin("C", 2, -8, 0),
            pin("C", 4, 8, 0),
            pin("C", 2, -32767, 0),
        ] {
            let mut device = connector()?;
            device.elements[0].drawing[0][1] = bad;
            assert!(encode("Socket", 0x105, &device).is_err());
        }
        let mut device = connector()?;
        assert!(encode("Bad,Name", 0x105, &device).is_err());
        assert!(encode("Socket", 0x106, &device).is_err());
        device.elements[0].drawing[0][0].body[19] |= 4;
        assert!(encode("Socket", 0x105, &device).is_err());
        device.elements[0].drawing[0].clear();
        assert!(encode("Socket", 0x105, &device).is_err());
        Ok(())
    }
}
