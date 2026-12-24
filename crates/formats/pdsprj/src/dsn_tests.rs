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
