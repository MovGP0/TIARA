/// A miniature OBSS symbol library containing a line and two terminals per device.
pub fn ddb(devices: &[(&str, i16)], body_y: i16) -> Vec<u8> {
    use tiara_circuit::ddb_device::{DEVICE_TAG, UNITS_PER_SQUARE};

    let mut file = tiara_circuit::obss::MAGIC.to_vec();
    file.extend_from_slice(&0_u32.to_le_bytes());
    for &(name, half_width) in devices {
        let mut device = 3_u32.to_le_bytes().to_vec();
        device.extend_from_slice(&[1, 0]);
        device.push(u8::try_from(name.len() + 1).unwrap());
        device.extend_from_slice(name.as_bytes());
        device.extend_from_slice(&[0, 2, b'U', 0]);
        device.extend_from_slice(&[0; 6]); // reserved word and empty number list
        device.extend_from_slice(&1_u32.to_le_bytes());
        device.extend_from_slice(&[0; 40]); // unrotated element, rectangles and fields
        device.extend_from_slice(&3_u32.to_le_bytes());

        let terminal = half_width * UNITS_PER_SQUARE;
        for (name, x, facing) in [("IN", -terminal, 0), ("OUT", terminal, 2)] {
            let mut pin = [0; 46];
            pin[0] = u8::try_from(name.len()).unwrap();
            pin[1..=name.len()].copy_from_slice(name.as_bytes());
            pin[19] = 32;
            pin[20] = facing;
            pin[21..23].copy_from_slice(&x.to_le_bytes());
            append_primitive(&mut device, 100, &pin);
        }
        let mut line = [0; 28];
        line[..2].copy_from_slice(&(-UNITS_PER_SQUARE).to_le_bytes());
        line[2..4].copy_from_slice(&body_y.to_le_bytes());
        line[4..6].copy_from_slice(&UNITS_PER_SQUARE.to_le_bytes());
        line[6..8].copy_from_slice(&body_y.to_le_bytes());
        append_primitive(&mut device, 101, &line);
        device.extend_from_slice(&0_u32.to_le_bytes());

        file.extend_from_slice(&DEVICE_TAG.to_le_bytes());
        file.extend_from_slice(&0x0102_u16.to_le_bytes());
        file.extend_from_slice(&u32::try_from(device.len()).unwrap().to_le_bytes());
        file.extend_from_slice(&device);
    }
    file.extend_from_slice(&[0xff, 0, 0, 0, 0, 0, 0, 0]);
    file
}

fn append_primitive(device: &mut Vec<u8>, kind: u32, body: &[u8]) {
    device.extend_from_slice(&kind.to_le_bytes());
    device.extend_from_slice(&0x0105_u32.to_le_bytes());
    device.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    device.extend_from_slice(body);
}
