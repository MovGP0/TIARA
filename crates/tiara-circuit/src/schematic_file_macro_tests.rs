use super::super::{MACRO_RECORD_TAG, component_label, embedded_range, native_macro, properties};
use super::{checked, circuit, decode, decode_container, obss_string, record};
use crate::schematic_document::{Document, Point, Rotation, Sheet, WireKind, reconciliation};
use std::path::Path;

fn host(revised: bool) -> Vec<u8> {
    let file = if revised {
        "native-half-adder-revised.tsc"
    } else {
        "native-half-adder.tsc"
    };
    let bytes = std::fs::read(
        Path::new(env!("TIARA_TEST_FIXTURES"))
            .join("digital")
            .join(file),
    )
    .unwrap();
    decode_container(&bytes)
        .unwrap()
        .records
        .into_iter()
        .find(|r| r.tag == MACRO_RECORD_TAG)
        .unwrap()
        .data
}

fn sheet(hosts: &[&[u8]]) -> Document {
    let mut records = record(0x7111, 0x55, b"opaque");
    for data in hosts {
        records.extend(record(MACRO_RECORD_TAG, 0x42, data));
    }
    records.extend(record(0xff, 0, &[]));
    decode(&circuit(&records, false)).unwrap()
}

fn pose(data: &[u8]) -> usize {
    component_label(0x42, data).unwrap().1
}
fn subtype(data: &[u8]) -> usize {
    data.len()
        - properties::prefix(0x42, &data[pose(data)..])
            .unwrap()
            .1
            .len()
}
fn embedded(data: &[u8]) -> std::ops::Range<usize> {
    embedded_range(data).unwrap().unwrap()
}

#[test]
fn reordered_terminals_and_repeated_units_keep_their_own_records() {
    let mut first = host(false);
    let at = pose(&first);
    first[at..at + 2].copy_from_slice(&[1, 1]);
    let mut second = host(true);
    let unit = embedded(&second).end + 1 + 12;
    second[unit..unit + 4].copy_from_slice(&3_u32.to_le_bytes());
    let mut live = Sheet::holding(sheet(&[&first, &second]));
    let d = live.document();
    let [a, b] = d.parts() else {
        panic!("two instances")
    };
    assert_eq!(a.rotation, Rotation::ThreeQuarters);
    assert!(a.mirrored);
    assert_eq!(a.native_package().unwrap().unit, 1);
    assert_eq!(b.native_package().unwrap().unit, 3);
    for p in [a, b] {
        let inner = d.macro_body(p.id).unwrap();
        let labels = d
            .native_macro_ports(p.id)
            .unwrap()
            .into_iter()
            .map(|id| {
                inner
                    .parts()
                    .iter()
                    .find(|v| v.id == id)
                    .unwrap()
                    .label
                    .as_str()
            })
            .collect::<Vec<_>>();
        assert_eq!(labels, ["A", "B", "Y", "C"]);
        assert_eq!(p.native_macro_package_names().unwrap(), labels);
    }
    assert!(
        reconciliation::current(d)
            .iter()
            .all(|row| row.reason.is_some())
    );
    live.draw_wire(Point::new(1, 2), Point::new(4, 2), WireKind::Wire)
        .unwrap();
    let saved = decode_container(&checked::encode(live.document()).unwrap().0).unwrap();
    let kept = saved
        .records
        .iter()
        .filter(|r| r.tag == MACRO_RECORD_TAG)
        .map(|r| &r.data)
        .collect::<Vec<_>>();
    assert_eq!(kept, [&first, &second]);
}

fn table(data: &mut Vec<u8>, rows: [&str; 4]) {
    data.extend(4_u32.to_le_bytes());
    for name in rows {
        data.extend(obss_string(name));
        data.extend([0; 4]);
    }
}

fn spice(aliases: [&str; 4]) -> Vec<u8> {
    let mut data = host(false);
    let offset = subtype(&data);
    data[offset..offset + 4].copy_from_slice(&[9, 1, 0x21, 0]);
    let mut tail = vec![0];
    tail.extend(obss_string(""));
    tail.push(1);
    table(&mut tail, ["C", "A", "Y", "B"]);
    table(&mut tail, aliases);
    tail.extend(obss_string(""));
    tail.extend([0; 8]);
    let range = embedded(&data);
    data.splice(range.start - 4..=range.end, tail);
    data
}

#[test]
fn spice_pin_alias_rows_resolve_by_name_only() {
    let data = spice(["Carry", "Left", "Result", "Right"]);
    let doc = sheet(&[&data]);
    let part = &doc.parts()[0];
    assert!(part.native_macro_is_spice());
    assert_eq!(
        part.native_macro_package_names().unwrap(),
        ["Left", "Right", "Result", "Carry"]
    );
    assert!(doc.native_macro_ports(part.id).is_err());
    let bad = sheet(&[&spice(["Carry", "Left", "Left", "Right"])]);
    assert!(bad.parts()[0].native_macro_package_names().is_none());
    let body = &data[pose(&data)..];
    for end in 0..body.len() {
        assert!(native_macro::read(0x42, &body[..end], None).is_none());
    }
}

#[test]
fn unsupported_opaque_and_invalid_drawings_never_supply_terminals() {
    for tag in [0x111_u16, 0x112] {
        let mut bytes = host(false);
        let at = subtype(&bytes);
        bytes[at..at + 2].copy_from_slice(&tag.to_le_bytes());
        let d = sheet(&[&bytes]);
        let p = &d.parts()[0];
        assert!(p.native_macro_drawing().is_none());
        assert!(p.native_package().is_none());
        assert!(d.native_macro_ports(p.id).is_err());
        let id = p.id;
        let mut live = Sheet::holding(d);
        live.select(id, false);
        live.rotate_selection(true);
        assert!(checked::encode(live.document()).is_err());
    }
    for change in [0, 1, 2] {
        let mut bytes = host(false);
        let i = bytes
            .windows(12)
            .position(|w| w == [100, 0, 0, 0, 5, 1, 0, 0, 46, 0, 0, 0])
            .unwrap()
            + 12;
        match change {
            0 => bytes[i + 1] = b'B',
            1 => bytes[i + 21] += 1,
            _ => bytes[i] = 99,
        }
        let doc = sheet(&[&bytes]);
        let p = &doc.parts()[0];
        assert!(p.native_macro_package_names().is_none());
        assert!(doc.native_macro_ports(p.id).is_err());
    }
}

#[test]
fn native_sharing_checks_both_owners_and_preserves_receiver_metadata() {
    let mut original = host(false);
    let at = pose(&original);
    original[at] = 2;
    let revised = host(true);
    let range = embedded(&revised);
    let date = range.start - 17;
    let target = sheet(&[&original]);
    let source = sheet(&[&revised]);
    let id = source.parts()[0].id.number();
    assert!(reconciliation::compare(&target, &source)[0].recommended);
    assert!(!reconciliation::compare(&source, &target)[0].recommended);
    for mut bytes in [revised.clone(), original.clone()] {
        bytes[date + 8] = 0;
        let unshared = sheet(&[&bytes]);
        assert!(
            reconciliation::compare(&target, &unshared)[0]
                .reason
                .is_some()
        );
        assert!(
            reconciliation::compare(&unshared, &source)[0]
                .reason
                .is_some()
        );
        bytes[date + 8] = 1;
        bytes.splice(date - 10..date - 8, obss_string("protected"));
        let locked = sheet(&[&bytes]);
        assert!(
            reconciliation::compare(&target, &locked)[0]
                .reason
                .as_deref()
                .unwrap_or_default()
                .contains("Protected")
        );
        assert!(
            reconciliation::compare(&locked, &source)[0]
                .reason
                .is_some()
        );
    }
    let mut staged = target.clone();
    assert!(reconciliation::copy(&mut staged, &source, &[id, u32::MAX]).is_err());
    assert!(staged.same_contents(&target));
    reconciliation::copy(&mut staged, &source, &[id]).unwrap();
    let mut live = Sheet::holding(target);
    assert!(reconciliation::commit(&mut live, &staged).unwrap());
    let saved = checked::encode(live.document()).unwrap().0;
    let records = decode_container(&saved).unwrap().records;
    let old = embedded(&original);
    original[date..date + 8].copy_from_slice(&revised[date..date + 8]);
    original.splice(
        old.start - 4..old.end,
        revised[range.start - 4..range.end].iter().copied(),
    );
    assert_eq!(
        records
            .iter()
            .find(|r| r.tag == MACRO_RECORD_TAG)
            .unwrap()
            .data,
        original
    );
    assert!(records.iter().any(|r| r.data == b"opaque"));
    assert!(
        reconciliation::compare(&decode(&saved).unwrap(), &source)[0]
            .reason
            .is_some()
    );
}
