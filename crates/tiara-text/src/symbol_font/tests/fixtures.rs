pub(super) fn put16(data: &mut [u8], at: usize, value: u16) {
    data[at..at + 2].copy_from_slice(&value.to_be_bytes());
}
pub(super) fn put32(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

pub(super) fn format4() -> Vec<u8> {
    let values = [
        4,
        54,
        0,
        8,
        8,
        2,
        0,
        0xf020,
        0xf063,
        0xf0fe,
        0xffff,
        0,
        0xf020,
        0xf061,
        0xf0fe,
        0xffff,
        5_u16.wrapping_sub(0xf020),
        2,
        11_u16.wrapping_sub(0xf0fe),
        1,
        0,
        6,
        0,
        0,
        0,
        7,
        8,
    ];
    values.into_iter().flat_map(u16::to_be_bytes).collect()
}

pub(super) fn font(map: Vec<u8>) -> Vec<u8> {
    let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 0, 0, 0, 0, 12];
    cmap.extend(map);
    font_with_cmap(cmap)
}

pub(super) fn font_with_cmap(cmap: Vec<u8>) -> Vec<u8> {
    let mut maxp = vec![0; 32];
    put32(&mut maxp, 0, 0x0001_0000);
    put16(&mut maxp, 4, 12);
    let mut os2 = vec![0; 78];
    put16(&mut os2, 64, 0xf020);
    let encoded: Vec<_> = "Test Ω Symbol"
        .encode_utf16()
        .flat_map(u16::to_be_bytes)
        .collect();
    let mut name = vec![0; 18];
    put16(&mut name, 2, 1);
    put16(&mut name, 4, 18);
    put16(&mut name, 6, 3);
    put16(&mut name, 8, 1);
    put16(&mut name, 10, 0x0409);
    put16(&mut name, 12, 1);
    put16(&mut name, 14, u16::try_from(encoded.len()).unwrap());
    name.extend_from_slice(&encoded);
    let mut data = vec![0; 76];
    put32(&mut data, 0, 0x0001_0000);
    put16(&mut data, 4, 4);
    for (index, (tag, body)) in [
        (b"cmap", cmap),
        (b"maxp", maxp),
        (b"OS/2", os2),
        (b"name", name),
    ]
    .into_iter()
    .enumerate()
    {
        while !data.len().is_multiple_of(4) {
            data.push(0);
        }
        let at = 12 + 16 * index;
        data[at..at + 4].copy_from_slice(tag);
        let offset = u32::try_from(data.len()).unwrap();
        put32(&mut data, at + 8, offset);
        put32(&mut data, at + 12, u32::try_from(body.len()).unwrap());
        data.extend_from_slice(&body);
    }
    data
}

pub(super) fn record(data: &[u8], tag: [u8; 4]) -> usize {
    (0..4)
        .map(|index| 12 + 16 * index)
        .find(|&at| &data[at..at + 4] == tag.as_slice())
        .unwrap()
}

pub(super) fn table(data: &[u8], tag: [u8; 4]) -> usize {
    let at = record(data, tag);
    usize::try_from(u32::from_be_bytes(
        data[at + 8..at + 12].try_into().unwrap(),
    ))
    .unwrap()
}
