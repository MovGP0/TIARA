use super::cern::{find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use std::collections::BTreeSet;
use tiara_parts::Terminal;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const PITCH: i32 = 2_540_000;
const NAMED: &str = "Mini PCIe [alt]";
const SPLIT: &str = "TYCO_1717831-1";

// Name, original reference, IEC reference, independent terminals per unit.
pub(super) const SOCKETS: &[(&str, &str, &str, &[usize])] = &[
    ("Mini PCIe", "SK", "XZA", &[52]),
    (NAMED, "SK", "XZA", &[52]),
    ("Mini PCIe Latch", "SK", "UA", &[1]),
    ("Mini PCIe Latch_Type1", "SK", "UA", &[3]),
    ("Mini PCIe_Type1", "SK", "XZA", &[54]),
    (SPLIT, "J", "XZA", &[27, 27]),
    ("E-TEC_LEH-210-S900", "SK", "X", &[10]),
    ("HAMAMATSU_E678-12-01", "SK", "XZA", &[12]),
    ("HAMAMATSU_E678-12-01 [alt]", "SK", "XZA", &[12]),
    ("RAFI_5.05.510.644-0000", "SK", "X", &[10]),
    ("SCHNEIDER_ZBZ01x", "SK", "X", &[6]),
    ("TO-XX-3 Transistor Socket", "SK", "X", &[3]),
    ("LED SPACER", "LDS", "UAC", &[0]),
    ("TO18-4 Spacer", "SK", "UA", &[0]),
    ("TO5 Spacer", "SK", "UA", &[0]),
    ("TO5-4 Spacer", "SK", "UA", &[0]),
];

// CERN 4fd4d5fe wire sites in 2.54 mm steps, with rows counted downwards.
fn site(name: &str, pad: u16) -> (u16, i32, i32) {
    let n = i32::from(pad);
    let even = pad.is_multiple_of(2);
    match name {
        "Mini PCIe" | NAMED | "Mini PCIe_Type1" | SPLIT => {
            // The one-unit symbols skip two rows at the key. The split one skips one.
            let (unit, x, gap) = match name {
                SPLIT => (if even { 2 } else { 1 }, -2, 1),
                NAMED if even => (1, 13, 2),
                _ => (1, if even { 9 } else { -2 }, 2),
            };
            let row =
                i32::from(pad.div_ceil(2)) + if pad > 16 { gap } else { 0 } + i32::from(pad > 52);
            (unit, x, row)
        }
        "Mini PCIe Latch" => (1, -5, 1),
        "Mini PCIe Latch_Type1" if pad == 3 => (1, 9, 1),
        "Mini PCIe Latch_Type1" => (1, -2, n - 1),
        "HAMAMATSU_E678-12-01" => {
            let row = [9, 7, 5, 3, 1, 2, 4, 6, 8, 10, 11, 12][usize::from(pad - 1)];
            (1, -2, row)
        }
        "RAFI_5.05.510.644-0000" if pad > 5 => (1, 9, 11 - n),
        "SCHNEIDER_ZBZ01x" if even => (1, 4, n),
        "SCHNEIDER_ZBZ01x" => (1, -2, n + 1),
        "TO-XX-3 Transistor Socket" => (1, 0, n),
        "E-TEC_LEH-210-S900" | "HAMAMATSU_E678-12-01 [alt]" | "RAFI_5.05.510.644-0000" => {
            (1, -2, n)
        }
        _ => panic!("unexpected terminal on {name}"),
    }
}

fn contact(name: &str, body: &Drawing, pin: &Terminal, pad: u16) {
    let (unit, x, row) = site(name, pad);
    let y = -row * PITCH;
    assert_eq!(pin.unit, unit, "{name} {pad}");
    assert_eq!(pin.position_nm, [x * PITCH, y], "{name} {pad}");
    assert_eq!(pin.angle, if x > 0 { 180 } else { 0 });
    assert_eq!(pin.length_nm, 2 * PITCH);
    assert!(!pin.hidden);
    assert_eq!(
        (pin.electrical.as_str(), pin.shape.as_str()),
        ("passive", "line")
    );
    if name != NAMED {
        assert_eq!(pin.name, pin.number);
    }

    let direction = if x > 0 { -1 } else { 1 };
    let tip = x * PITCH + direction * pin.length_nm;
    let mut arcs = body
        .artwork
        .graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Arc { mid, .. } if mid == [tip, y]));
    // The two TE hold-down tabs and both latches connect directly.
    if pad > 52 || name.starts_with("Mini PCIe Latch") {
        assert!(arcs.next().is_none(), "{name} {pad}");
        return;
    }
    let arc = arcs
        .next()
        .unwrap_or_else(|| panic!("missing socket arc on {name} {pad}"));
    assert!(arcs.next().is_none(), "{name} {pad}");
    assert_eq!(arc.fill, Fill::None);
    if let Geometry::Arc { start, end, .. } = arc.geometry {
        let radius = direction * (start[0] - tip);
        assert!(radius > 0);
        assert_eq!(start[0], end[0]);
        assert_eq!(start[1] - y, y - end[1]);
        assert_eq!((start[1] - y).abs(), radius);
    }
}

#[test]
fn special_sockets_preserve_all_wire_sites_and_keep_spacers_mechanical() -> Result<(), String> {
    let items = library("Sockets")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("special-sockets.tsm");
    let mut checked = 0;
    for &(name, native, _, counts) in SOCKETS {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.field("Reference"), native, "{name}");
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
        assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
        let total = counts.iter().sum::<usize>();
        assert_eq!(symbol.pins.len(), total, "{name}");
        if total == 0 {
            assert!(
                symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom,
                "{name}"
            );
        }
        let mut expected: BTreeSet<_> = (1..=total).map(|n| n.to_string()).collect();
        for (unit, &count) in (1_u16..).zip(counts) {
            let (ends, standard) = probe_unit(item, unit, 1, &[], &saved)?;
            let (other, iec) = probe_unit(item, unit, 2, &[], &saved)?;
            assert_eq!(ends, other, "{name} unit {unit}");
            assert_eq!(standard.pins, iec.pins);
            assert_eq!(iec.pins.len(), count, "{name} unit {unit}");
            assert!(!iec.artwork.graphics.is_empty(), "{name}");
            for view in [&standard, &iec] {
                assert!(view.bonds.is_empty() && view.supplies.is_empty());
            }
            for pin in &iec.pins {
                assert!(expected.remove(&pin.number), "{name} pad {}", pin.number);
                let pad = pin.number.parse::<u16>().map_err(|why| why.to_string())?;
                assert_eq!(pin.unit, unit);
                contact(name, &iec, pin, pad);
                checked += 1;
            }
        }
        assert!(expected.is_empty(), "{name} missing {expected:?}");
    }
    assert_eq!(checked, 269);
    Ok(())
}

#[test]
fn mini_pcie_alternate_follows_mini_card_revision_1_2() -> Result<(), String> {
    // PCI Express Mini Card revision 1.2, table 3-6, odd and even pins by row.
    let rows = [
        ["~{WAKE}", "+3.3Vaux"],
        ["COEX1", "GND"],
        ["COEX2", "1.5V"],
        ["~{CLKREQ}", "UIM_PWR"],
        ["GND", "UIM_DATA"],
        ["REFCLK-", "UIM_CLK"],
        ["REFCLK+", "UIM_RESET"],
        ["GND", "UIM_VPP"],
        ["RSVD", "GND"],
        ["RSVD", "~{W_DISABLE}"],
        ["GND", "~{PERST}"],
        ["PERn0", "+3.3Vaux"],
        ["PERp0", "GND"],
        ["GND", "+1.5V"],
        ["GND", "SMB_CLK"],
        ["PETn0", "SMB_DATA"],
        ["PETp0", "GND"],
        ["GND", "USB_D-"],
        ["GND", "USB_D+"],
        ["+3.3Vaux", "GND"],
        ["+3.3Vaux", "~{LED_WWAN}"],
        ["GND", "~{LED_WLAN}"],
        ["RSVD", "~{LED_WPAN}"],
        ["RSVD", "+1.5V"],
        ["RSVD", "GND"],
        ["RSVD", "+3.3Vaux"],
    ];
    let items = library("Sockets")?;
    let Asset::Symbol(symbol) = &find(&items, NAMED)?.asset else {
        return Err(NAMED.to_owned());
    };
    for (number, signal) in (1..=52).zip(rows.into_iter().flatten()) {
        let pad = number.to_string();
        let pin = symbol
            .pins
            .iter()
            .find(|p| p.number == pad)
            .ok_or("missing Mini PCIe contact")?;
        assert_eq!(pin.name, signal, "Mini PCIe {number}");
    }
    Ok(())
}
