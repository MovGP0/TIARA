use super::*;

// An independent two-point wire and junction, followed by an empty default sheet.
fn example() -> io::Result<(Vec<u8>, Vec<u8>, usize)> {
    fn offset(data: &[u8]) -> io::Result<[u8; 4]> {
        u32::try_from(data.len())
            .map(u32::to_le_bytes)
            .map_err(io::Error::other)
    }
    let mut data = b"ISIS SCHEMATIC FILE\x1a".to_vec();
    let pointer = data.len();
    data.extend([0; 4]);
    let first = offset(&data)?;
    let header=b"ISIS CIRCUIT FILE\x1a\x00\x01\x00\x01\x00\x01\x00\xc0\x92\x83\x01\x20\x4d\x0f\x01\x00\x00OBJECT DATA\0";
    data.extend(header);
    let wire = offset(&data)?;
    data.extend([0, 29, 0, 0, 0]);
    data.extend([0; 18]);
    data.extend(b"\x02\x7fWIRE\0\0\0\x02\0");
    for coordinate in [-100_i32, 230, 120, 99] {
        data.extend(coordinate.to_le_bytes());
    }
    data.push(1);
    data.extend([0; 8]);
    let reference = data.len();
    data.extend(wire);
    data.extend([0; 12]);
    data.push(255);
    let second = offset(&data)?;
    data.extend(header);
    data.push(255);
    let trailer = offset(&data)?;
    data[pointer..pointer + 4].copy_from_slice(&trailer);
    data.extend(b"\x02\0\x03\0\0\0\x06CCT000\0\0");
    data.extend(first);
    data.extend(b"\x02\0\0\0\x0b__DEFAULT__\0\0");
    data.extend(second);
    let cache = b"\x05\0\0\0\x01\0\0\0\x01\0\0\0\0\0\0\0\x04ROOT".to_vec();
    Ok((data, cache, reference))
}

#[test]
fn absolute_pointers_must_land_on_real_wire_records() -> io::Result<()> {
    let (mut data, cache, pointer) = example()?;
    let doc = parse(&data, &cache)?;
    assert_eq!(doc.wires[0].points, [[-100, 230], [120, 99]]);
    assert_eq!(doc.junctions[0].wires[0], doc.wires[0].offset);
    for end in 0..data.len() {
        assert!(parse(&data[..end], &cache).is_err());
    }
    data[pointer] += 1;
    assert!(parse(&data, &cache).is_err());
    Ok(())
}

#[test]
fn version_847_root_can_have_a_different_header_than_the_default_sheet() -> io::Result<()> {
    let (mut data, cache, _) = example()?;
    let first = b"ISIS SCHEMATIC FILE\x1a".len() + 4;
    data[first + 19] = 14;
    let doc = parse(&data, &cache)?;
    assert_eq!(doc.sheet, "CCT000");
    assert_eq!(doc.wires.len(), 1);
    data[first + 19] = 15;
    assert!(parse(&data, &cache).is_err());
    Ok(())
}

#[test]
fn drawing_frames_must_end_at_the_next_record() -> io::Result<()> {
    let mut data = vec![0; 12];
    data.extend(59u32.to_le_bytes());
    data.extend(52u32.to_le_bytes());
    data.extend([0, 2, 33, 0, 0, 0]);
    data.extend([0; 18]);
    data.extend(b"\x02\x7fTEMPLATE\0");
    data.extend([0; 16]);
    data.push(255);
    let mut reader = Reader(&data);
    assert_eq!(reader.drawing()?.body, data[12..71]);
    assert_eq!(reader.0, [255]);
    for end in 0..71 {
        assert!(Reader(&data[..end]).drawing().is_err());
    }
    data[16] += 1;
    assert!(Reader(&data).drawing().is_err());
    Ok(())
}

#[test]
fn generator_wire_slots_follow_the_property_storage() -> io::Result<()> {
    for inline in [false, true] {
        let mut data = vec![0; 12];
        data.extend(b"\x01\0\x02M1\x06$DCGEN");
        let text = b"{VALUE=5}";
        for (kind, label) in [
            ("GENERATOR LABEL", b"DC".as_slice()),
            ("PROPERTIES", if inline { text.as_slice() } else { &[] }),
        ] {
            data.extend([255, u8::try_from(label.len()).map_err(io::Error::other)?]);
            data.extend(label);
            data.extend([0; 32]);
            data.extend([255, 1, 0]);
            data.extend(kind.as_bytes());
            data.extend([0; 5]);
        }
        data.extend(9u32.to_le_bytes());
        if !inline {
            data.extend(text);
        }
        let flag = data.len() + 1;
        data.extend([0, u8::from(inline)]);
        data.extend(100u32.to_le_bytes());
        let other = if inline { 200u32 } else { 0 };
        data.extend(other.to_le_bytes());
        data.push(0);
        data.extend(4u32.to_le_bytes());
        let g = Reader(&data).generator(42)?;
        assert_eq!(g.wires, [100, other]);
        assert_eq!(
            g.property_block.as_deref().unwrap_or(&g.properties.text),
            "{VALUE=5}"
        );
        data[flag] ^= 1;
        assert!(Reader(&data).generator(42).is_err());
    }
    Ok(())
}

fn cached_part(index: u32, reference: &str) -> Component {
    let empty = Label {
        text: String::new(),
        position: [0; 2],
        visible: false,
        font: String::new(),
        kind: String::new(),
    };
    Component {
        index,
        offset: index * 100,
        reference: Label {
            text: reference.into(),
            ..empty.clone()
        },
        value: empty.clone(),
        subcircuit: empty.clone(),
        properties: empty,
        property_block: None,
        device: String::new(),
        position: [0; 2],
        angle_tenths: 0,
        pins: vec![Pin {
            wire: 0,
            name: None,
            number: None,
        }],
    }
}

fn indexed_cache(entries: &[(u32, u32, &str, &str)]) -> io::Result<Vec<u8>> {
    let mut data = vec![];
    let words = |data: &mut Vec<u8>, values: &[u32]| {
        for v in values {
            data.extend(v.to_le_bytes());
        }
    };
    words(&mut data, &[7, 1, 1, 0]);
    data.extend(b"\x04ROOT");
    data.extend([0; 5]);
    words(&mut data, &[1, 1, 2, 2, 1, 1]);
    data.push(0);
    words(&mut data, &[10, 0, 3, 2, 0]);
    data.extend(b"\x03top");
    words(
        &mut data,
        &[
            10,
            0,
            u32::try_from(entries.len()).map_err(io::Error::other)?,
        ],
    );
    for &(ordinal, id, reference, name) in entries {
        words(&mut data, &[ordinal, 2, 0, id]);
        data.push(u8::try_from(reference.len()).map_err(io::Error::other)?);
        data.extend(reference.as_bytes());
        words(&mut data, &[1]);
        data.push(u8::try_from(name.len()).map_err(io::Error::other)?);
        data.extend(name.as_bytes());
        data.push(0);
        words(&mut data, &[0, 0, u32::MAX]);
    }
    Ok(data)
}

#[test]
fn second_sheet_cache_uses_target_ids_for_unnamed_parts() -> io::Result<()> {
    let objects = BTreeMap::from([(8, 0), (4, 1)]);
    let parts = || [cached_part(8, ""), cached_part(4, "")];
    let mut loaded = parts();
    let data = indexed_cache(&[(1, 4, "", "D0"), (2, 8, "", "Q0")])?;
    pin_cache(&data, &objects, &mut loaded)?;
    assert_eq!(loaded[0].pins[0].name.as_deref(), Some("Q0"));
    assert_eq!(loaded[1].pins[0].name.as_deref(), Some("D0"));
    for entry in [
        (1, 8, "", "Q0"),
        (2, 4, "", "Q0"),
        (2, 9, "", "Q0"),
        (2, 8, "U1", "Q0"),
    ] {
        let wrong = indexed_cache(&[(1, 4, "", "D0"), entry])?;
        assert!(pin_cache(&wrong, &objects, &mut parts()).is_err());
    }
    let mut bad = parts();
    bad[0].pins.clear();
    assert!(pin_cache(&data, &objects, &mut bad).is_err());
    assert!(pin_cache(&data[..data.len() - 1], &objects, &mut parts()).is_err());
    Ok(())
}
