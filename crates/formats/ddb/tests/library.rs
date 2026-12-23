use tiara_format_ddb::{DEVICE_TAG, Device, Library, Record, ShortString};
use tiara_obss::{END_TAG, Error, MAGIC};

fn record(out: &mut Vec<u8>, tag: u16, version: u16, payload: &[u8]) -> Result<(), Error> {
    out.extend(tag.to_le_bytes());
    out.extend(version.to_le_bytes());
    out.extend(
        u32::try_from(payload.len())
            .map_err(|_| Error::NotAnObssFile)?
            .to_le_bytes(),
    );
    out.extend(payload);
    Ok(())
}

#[test]
fn raw_fields_survive_edits_and_truncation_is_detected() -> Result<(), Error> {
    let mut bytes = MAGIC.to_vec();
    bytes.extend(9u32.to_le_bytes());
    record(&mut bytes, 0x400, 7, b"unknown")?;
    let mut payload = 4u32.to_le_bytes().to_vec();
    payload.extend([9, 7, 4, b'X', 0, 0x80, 0xff, 0, 1, 2]);
    payload.extend([0; 8]);
    record(&mut bytes, DEVICE_TAG, 0x102, &payload)?;
    record(&mut bytes, END_TAG, 2, &[17])?;
    for end in 0..bytes.len() {
        assert!(Library::parse(&bytes[..end]).is_err());
    }
    bytes.extend([4, 3, 2]);
    let mut library = Library::parse(&bytes)?;
    assert_eq!(library.encode()?, bytes);
    let Record::Device { device, .. } = &mut library.records[1] else {
        return Err(Error::NotAnObssFile);
    };
    assert_eq!(device.name.text(), b"X");
    assert_eq!(device.reserved, 513);
    device.label = ShortString::from_text("U")?;
    let edited = library.encode()?;
    assert_eq!(Library::parse(&edited)?, library);
    assert!(edited.ends_with(&[17, 4, 3, 2]));
    Ok(())
}

#[test]
fn version_and_lengths_are_checked() {
    let mut d = Device::default();
    assert!(d.encode(0x102).is_err());
    d.name = ShortString(vec![1; 256]);
    assert!(d.encode(0x100).is_err());
    let mut payload = vec![0; 9];
    payload.extend(u32::MAX.to_le_bytes());
    assert!(tiara_format_ddb::read_device(&payload, 0x100, 0).is_err());
}
