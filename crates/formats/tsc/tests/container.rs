use tiara_format_tsc::{
    CIRCUIT_NAME, Container, Descriptor, EMBEDDED_CIRCUIT_TAG, Error, Record, decode,
    decode_embedded, encode,
};
use tiara_obss::END_TAG;

fn record(tag: u16, data: &[u8]) -> Record {
    Record {
        tag,
        version: 4,
        data: data.to_vec(),
    }
}

#[test]
fn raw_and_zlib_keep_unknown_fields_and_records() -> Result<(), Error> {
    for compressed in [false, true] {
        let mut descriptor = Descriptor {
            revision: 8,
            flags: 0x100 | u32::from(compressed),
            ..Descriptor::default()
        };
        descriptor.fields.extend([0xb0, 0x0b, 0x1e]);
        let records = vec![record(0x7aff, b"opaque"), record(END_TAG, &[])];
        let mut container = Container::new(Some(descriptor.clone()), records.clone());
        container.revision = 123;
        let bytes = encode(&container)?;
        assert_eq!(&bytes[..11], b"OBSS\x1a\x01\0{\0\0\0");
        let mut opened = decode(&bytes)?;
        assert_eq!(opened.descriptor, Some(descriptor));
        assert_eq!(opened.records, records);
        assert_eq!(encode(&opened)?, bytes);
        opened.records[0].data.push(0xfe);
        assert_eq!(decode(&encode(&opened)?)?.records, opened.records);
        for n in [0, 6, 12, 20, bytes.len() - 1] {
            assert!(decode(&bytes[..n]).is_err());
        }
        let mut extra = bytes;
        extra.push(0);
        assert!(decode(&extra).is_err());
    }
    Ok(())
}

#[test]
fn embedded_stream_has_its_own_framing() -> Result<(), Error> {
    let mut group = vec![10];
    group.extend(CIRCUIT_NAME.as_bytes());
    group.push(0);
    let mut file = Container::new(
        None,
        vec![record(EMBEDDED_CIRCUIT_TAG, &group), record(END_TAG, &[])],
    );
    let bytes = encode(&file)?;
    assert_eq!(decode_embedded(&bytes)?.records, file.records);
    assert!(matches!(decode(&bytes), Err(Error::NotACircuit)));
    file.records[0].data[1] = 0;
    assert!(encode(&file).is_err());
    file.records.clear();
    assert!(encode(&file).is_err());
    Ok(())
}
#[test]
fn only_standalone_payloads_can_end_without_a_marker() -> Result<(), Error> {
    let mut file = Container::new(
        Some(Descriptor::default()),
        vec![record(0x0200, b"\x0a$Circuit$\0")],
    );
    let bytes = encode(&file)?;
    assert_eq!(decode(&bytes)?.records, file.records);
    file.descriptor = None;
    assert!(encode(&file).is_err());
    Ok(())
}
