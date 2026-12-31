use super::cern::{find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, Item};
use std::collections::BTreeMap;
use tiara_parts::Terminal;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const PITCH: i32 = 2_540_000;

// Numbered module contacts exclude CASE, which belongs to the socket.
pub(super) const SOCKETS: &[(&str, &str, u16, &[usize])] = &[
    ("MINI-DIMM_DDR3", "J", 244, &[130, 114]),
    ("MINI-DIMM_DDR3 [alt]", "J", 244, &[130, 114]),
    ("MOLEX_87782-3003", "SK", 244, &[130, 114]),
    ("MOLEX_87782-3003_a", "SK", 244, &[130, 114]),
    ("MOLEX_87918-0001", "SK", 244, &[130, 114]),
    ("RDIMM_DDR3", "J", 240, &[96, 144]),
    ("RDIMM_DDR3 [alt]", "J", 240, &[130, 110]),
    ("TYCO_1473005-4", "SK", 200, &[100, 100]),
    ("TYCO_1981284-4", "SK", 200, &[100, 100]),
    ("TYCO_1981284-4_a", "SK", 200, &[88, 41, 14, 57]),
    ("TYCO_2-2013022-1", "SK", 204, &[100, 104]),
    ("TYCO_2013310-1", "SK", 204, &[100, 104]),
    ("AMPHENOL_DDR4288V0213TF", "SK", 288, &[144, 144]),
    ("TYCO_2308107-6", "SK", 288, &[144, 144]),
    ("TYCO_2309407-1", "SK", 260, &[144, 117]),
    ("TYCO_2309407-1_a", "J", 260, &[44, 99, 24, 94]),
    ("TYCO_2309407-1_a [alt]", "J", 260, &[130, 131]),
    ("TYCO_2309409-1", "SK", 260, &[144, 116]),
    ("TYCO_2309409-1_a", "SK", 260, &[31, 30, 34, 25, 30, 33, 77]),
    ("TYCO_2309410-1", "SK", 260, &[144, 116]),
];

fn contact(body: &Drawing, pin: &Terminal) {
    let [x, y] = pin.position_nm;
    let direction = match pin.angle {
        0 => 1,
        180 => -1,
        _ => panic!("unexpected angle on {}", pin.number),
    };
    let tip = x + direction * pin.length_nm;
    let mut arcs = body
        .artwork
        .graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Arc { mid, .. } if mid == [tip, y]));
    if pin.number == "CASE" {
        assert!(arcs.next().is_none());
        return;
    }
    let arc = arcs
        .next()
        .unwrap_or_else(|| panic!("missing socket arc on {}", pin.number));
    assert!(arcs.next().is_none());
    assert_eq!(arc.fill, Fill::None);
    if let Geometry::Arc { start, end, .. } = arc.geometry {
        assert!(direction * (start[0] - tip) > 0);
        assert_eq!(start[0], end[0]);
        assert_ne!(start[1], end[1]);
        assert_eq!(start[1] - y, y - end[1]);
    }
}

#[test]
fn memory_sockets_keep_every_contact_independent_in_both_styles() -> Result<(), String> {
    let items = library("Sockets")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("memory.tsm");
    for &(name, reference, total, counts) in SOCKETS {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.field("Reference"), reference, "{name}");
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
        assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
        assert_eq!(symbol.pins.len(), counts.iter().sum::<usize>());
        let mut numbers = Vec::new();
        for (unit, &count) in (1_u16..).zip(counts) {
            let (ends, standard) = probe_unit(item, unit, 1, &[], &saved)?;
            let (other, iec) = probe_unit(item, unit, 2, &[], &saved)?;
            assert_eq!(ends, other, "{name} unit {unit}");
            assert_eq!(standard.pins, iec.pins);
            assert_eq!(iec.pins.len(), count, "{name} unit {unit}");
            for view in [&standard, &iec] {
                assert!(view.bonds.is_empty() && view.supplies.is_empty());
            }
            for pin in &iec.pins {
                assert_eq!(pin.unit, unit);
                assert!(!pin.hidden);
                assert_eq!(
                    (pin.electrical.as_str(), pin.shape.as_str()),
                    ("passive", "line")
                );
                contact(&iec, pin);
                numbers.push(pin.number.clone());
            }
        }
        let mut expected: Vec<_> = (1..=total).map(|p| p.to_string()).collect();
        if name.starts_with("TYCO_2309407-1") {
            expected.push("CASE".to_owned());
        }
        expected.sort_unstable();
        numbers.sort_unstable();
        assert_eq!(numbers, expected, "{name}");
    }
    Ok(())
}

fn pins<'a>(items: &'a [Item], name: &str) -> Result<BTreeMap<&'a str, &'a Terminal>, String> {
    let Asset::Symbol(symbol) = &find(items, name)?.asset else {
        return Err(name.to_owned());
    };
    Ok(symbol.pins.iter().map(|p| (p.number.as_str(), p)).collect())
}

#[test]
fn repaired_alternates_keep_existing_wire_sites_and_use_the_correct_module_names()
-> Result<(), String> {
    let items = library("Sockets")?;
    for (name, count) in [("RDIMM_DDR3 [alt]", 240), ("TYCO_2309407-1_a [alt]", 244)] {
        let contacts = pins(&items, name)?;
        // Both received layouts used the Mini-DIMM split after 65 rows on each side.
        for n in 1..=count {
            let right = n > 122;
            let index = if right { n - 122 } else { n };
            let (unit, row) = if index > 65 {
                (2, index - 65)
            } else {
                (1, index)
            };
            let (x, angle) = if right { (12, 180) } else { (-2, 0) };
            let pin = contacts[n.to_string().as_str()];
            assert_eq!(
                (pin.unit, pin.angle, pin.length_nm),
                (unit, angle, 2 * PITCH)
            );
            assert_eq!(pin.position_nm, [x * PITCH, -row * PITCH], "{name} {n}");
        }
    }
    let expanded = pins(&items, "TYCO_2309407-1_a [alt]")?;
    for n in 245..=261 {
        let number = if n == 261 {
            "CASE".to_owned()
        } else {
            n.to_string()
        };
        let (x, row, angle) = if n <= 252 {
            (-2, n - 187, 0)
        } else if n <= 260 {
            (12, n - 195, 180)
        } else {
            (-2, 66, 0)
        };
        let pin = expanded[number.as_str()];
        assert_eq!((pin.unit, pin.angle, pin.length_nm), (2, angle, 2 * PITCH));
        assert_eq!(pin.position_nm, [x * PITCH, -row * PITCH], "{number}");
    }
    for (base, alternate) in [
        ("MINI-DIMM_DDR3", "MINI-DIMM_DDR3 [alt]"),
        ("MINI-DIMM_DDR3", "MOLEX_87782-3003_a"),
        ("RDIMM_DDR3", "RDIMM_DDR3 [alt]"),
        ("TYCO_1981284-4", "TYCO_1981284-4_a"),
        ("TYCO_2309407-1_a", "TYCO_2309407-1_a [alt]"),
    ] {
        let other = pins(&items, alternate)?;
        for (number, pin) in pins(&items, base)? {
            assert_eq!(pin.name, other[number].name, "{alternate} {number}");
        }
    }
    Ok(())
}

#[test]
fn memory_profiles_distinguish_ddr_signals_from_jetson_io() -> Result<(), String> {
    let items = library("Sockets")?;
    let rdimm = pins(&items, "RDIMM_DDR3")?;
    assert_eq!(rdimm["134"].name, "DM1/_TDQS10");
    assert_eq!(rdimm["135"].name, "NU/_TDQS10#");
    assert_eq!(rdimm["147"].name, "DQ23");
    assert_eq!(pins(&items, "TYCO_1981284-4")?["83"].name, "NC/~{S2}");
    let ddr = pins(&items, "TYCO_2309407-1_a")?;
    for (lane, pad) in [12, 33, 54, 75, 178, 199, 220, 241, 96].iter().enumerate() {
        assert_eq!(
            ddr[pad.to_string().as_str()].name,
            format!("~{{DM{lane}}}/~{{DBI{lane}}}")
        );
    }
    assert_eq!(ddr["CASE"].name, "CASE");
    let jetson = pins(&items, "TYCO_2309409-1_a")?;
    for (unit, pad, signal) in [
        (1, "91", "SPI0_SCK"),
        (2, "111", "USB0_D_P"),
        (3, "12", "CSI0_CLK_P"),
        (4, "240", "SLEEP/~{WAKE}"),
        (5, "78", "DSI_CLK_P"),
        (6, "179", "~{PCIE_WAKE}"),
        (7, "1", "GND"),
    ] {
        let pin = jetson[pad];
        assert_eq!((pin.unit, pin.name.as_str()), (unit, signal));
    }
    for n in 251..=260 {
        assert_eq!(jetson[n.to_string().as_str()].name, "VDD_IN");
    }
    Ok(())
}
