use super::{CLOCK, Device, PULSE, SN74190, component_label, data_start, decode, devices};
use crate::{
    ddb_device::Facing,
    schematic_document::{Point, Sheet},
    schematic_file::{self, NativeRecord},
    symbol_library::{SymbolLibrary, native_fallback, stock_symbol_for_native_tag},
};

const SOURCE: &[u8] = include_bytes!(concat!(
    env!("TIARA_TEST_FIXTURES"),
    "/digital/sn74190-bus.tsc"
));

fn counter() -> NativeRecord {
    schematic_file::decode_container(SOURCE)
        .unwrap()
        .records
        .into_iter()
        .find(|r| r.tag == SN74190)
        .unwrap()
}

#[test]
fn sn74190_pins_follow_package_numbers_and_survive_native_edits() {
    assert!(stock_symbol_for_native_tag(SN74190).is_none());
    let doc = schematic_file::decode(SOURCE).unwrap();
    assert_eq!(schematic_file::checked::encode(&doc).unwrap().0, SOURCE);
    let mut sheet = Sheet::holding(doc);
    let id = sheet.part_called("U1").unwrap();
    let part = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.id == id)
        .unwrap();
    assert_eq!(part.pins.len(), 14);
    assert_eq!(sheet.document().native_component_class(id), Some(SN74190));
    assert_eq!(devices(sheet.document()).unwrap()[&id], Device::Sn74190);
    for (x, facing, names) in [
        (
            -1,
            Facing::Left,
            &["4", "5", "14", "11", "15", "1", "10", "9"][..],
        ),
        (11, Facing::Right, &["12", "13", "3", "2", "6", "7"][..]),
    ] {
        for (row, &name) in (1..).zip(names) {
            let pin = part.pins.iter().find(|p| p.name == name).unwrap();
            assert_eq!(pin.offset, Point::new(x, row * 2));
            assert_eq!(pin.facing, facing);
        }
    }
    assert!(sheet.rename(id, "Counter"));
    sheet.select(id, false);
    sheet.rotate_selection(true);
    sheet.mirror_selection();
    let bytes = schematic_file::checked::encode(sheet.document()).unwrap().0;
    let reopened =
        schematic_file::read_bytes_with_symbols(&bytes, &mut SymbolLibrary::at(None)).unwrap();
    let saved = reopened
        .parts()
        .iter()
        .find(|p| p.label == "Counter")
        .unwrap();
    let edited = sheet
        .document()
        .parts()
        .iter()
        .find(|p| p.id == id)
        .unwrap();
    assert_eq!(saved.pin_places(), edited.pin_places());
    assert_eq!(saved.native_package(), edited.native_package());
    assert_eq!(devices(&reopened).unwrap()[&saved.id], Device::Sn74190);
}

#[test]
fn sn74190_revision_and_terminal_table_are_checked_before_timing() {
    let record = counter();
    let (_, pose) = component_label(record.version, &record.data).unwrap();
    let model = data_start(&record).unwrap();
    let flags = record.data.len() - 72;
    for at in [
        pose,
        pose + 1,
        pose + 2,
        model - 1,
        model,
        model + 1,
        model + 10,
        flags,
        flags + 13,
        flags + 14,
        flags + 15,
        flags + 47,
        flags + 71,
    ] {
        let mut bad = record.clone();
        bad.data[at] = 0xff;
        assert!(decode(&bad).is_err(), "offset {at}");
    }
    let mut bad = record.clone();
    bad.data.pop();
    assert!(decode(&bad).is_err());
    bad.data.extend([0, 0]);
    assert!(decode(&bad).is_err());
    let mut wide = record;
    wide.version = 0x44;
    wide.data.splice(9..pose, [2, 0, 0, 0, b'U', 0, b'1', 0]);
    for option in [0, 2, 47, 99] {
        let n = wide.data.len();
        wide.data[n - 72 + 13] = option;
        assert_eq!(decode(&wide), Ok(Device::Sn74190));
    }
    wide.version = 0x45;
    assert!(decode(&wide).is_err());
}

#[test]
fn two_pin_digital_source_fallback_drives_the_origin_and_returns_below() {
    for tag in [PULSE, CLOCK] {
        let symbol = native_fallback(tag).unwrap();
        assert_eq!(symbol.pins.len(), 2);
        let offset = |name| symbol.pins.iter().find(|p| p.name == name).unwrap().offset;
        assert_eq!(offset("2"), Point::default());
        assert_eq!(offset("1"), Point::new(0, 5));
    }
}
