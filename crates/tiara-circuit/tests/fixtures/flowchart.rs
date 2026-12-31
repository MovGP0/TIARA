//! Synthetic uncompressed TSC circuits with one or two independently owned
//! PIC16F73 records. Callers supply the program from their own test codec.

pub fn circuit(payload: &[u8]) -> Vec<u8> {
    build(&[payload], 0x42)
}

pub fn modern_circuit(payload: &[u8]) -> Vec<u8> {
    build(&[payload], 0x44)
}

pub fn pair(first: &[u8], second: &[u8]) -> Vec<u8> {
    build(&[first, second], 0x42)
}

fn string(text: &str) -> Vec<u8> {
    let mut field = vec![u8::try_from(text.len() + 1).unwrap_or_default()];
    field.extend(text.as_bytes());
    field.push(0);
    field
}

fn record(tag: u16, version: u16, bytes: &[u8]) -> Vec<u8> {
    let mut row = tag.to_le_bytes().to_vec();
    row.extend(version.to_le_bytes());
    row.extend(u32::try_from(bytes.len()).unwrap_or_default().to_le_bytes());
    row.extend(bytes);
    row
}

fn symbol(name: &str) -> Vec<u8> {
    let mut bytes = 0x101_u16.to_le_bytes().to_vec();
    bytes.extend(3_u32.to_le_bytes());
    bytes.extend([1, 0]);
    bytes.extend(string(name));
    bytes.extend(string("U"));
    bytes.extend([0; 6]); // reserved, no parameter slots
    bytes.extend(1_u32.to_le_bytes()); // one element
    bytes.extend([0; 40]); // style, bounds and metadata
    bytes.extend(2_u32.to_le_bytes()); // drawing
    for (name, x, direction) in [(b"RA0", -8_i16, 0), (b"RC0", 8, 2)] {
        let mut pin = [0; 42];
        pin[0] = 3;
        pin[1..4].copy_from_slice(name);
        pin[20] = direction;
        pin[21..23].copy_from_slice(&x.to_le_bytes());
        bytes.extend(100_u32.to_le_bytes());
        bytes.extend(0x103_u32.to_le_bytes());
        bytes.extend(42_u32.to_le_bytes());
        bytes.extend(pin);
    }
    bytes.extend([0; 4]);
    bytes
}

fn host(index: u8, payload: &[u8], version: u16) -> Vec<u8> {
    let name = "PIC16F73";
    let mut bytes = vec![index * 64, 0, 64, 0, 0, 0, 0, 0, 0];
    let label = format!("U{index}");
    if version == 0x44 {
        bytes.extend(2_u32.to_le_bytes());
        bytes.extend(label.encode_utf16().flat_map(u16::to_le_bytes));
    } else {
        bytes.extend(string(&label));
    }
    bytes.extend([0; 6]); // pose and sequence
    bytes.extend(string(&format!("TIARA_UNIT_{index}")));
    bytes.extend(string("")); // no package
    bytes.push(0);
    bytes.extend(0x111_u16.to_le_bytes());
    let revision: u16 = if version == 0x44 { 0x3b } else { 0x34 };
    bytes.extend(revision.to_le_bytes());
    for text in [name, name, "", name] {
        bytes.extend(string(text));
    }
    if version == 0x44 {
        bytes.extend(9_u32.to_le_bytes());
        bytes.extend(b"Flowchart");
    } else {
        bytes.extend([0; 4]);
    }
    bytes.extend([1, 3]);
    bytes.extend(symbol(name));
    bytes.extend(string("")); // unlocked
    bytes.extend([0; 17]); // dates, private instance
    bytes.extend(payload);
    let mut tail = [0; 52];
    tail[12] = 1;
    tail[42] = 1;
    tail[50] = 1;
    bytes.extend(tail);
    bytes
}

fn build(programs: &[&[u8]], version: u16) -> Vec<u8> {
    let mut source = b"OBSS\x1a\x01\0".to_vec();
    source.extend([0; 4]);
    let mut descriptor = Vec::new();
    for field in ["Circuit Description", "V1.10", "", "", "TIARA", ""] {
        descriptor.extend(string(field));
    }
    descriptor.extend([0; 4]);
    source.extend(record(2, 0, &descriptor));
    for (index, program) in (1_u8..).zip(programs) {
        source.extend(record(0x23a, version, &host(index, program, version)));
    }
    source.extend(record(0xff, 0, &[]));
    source
}
