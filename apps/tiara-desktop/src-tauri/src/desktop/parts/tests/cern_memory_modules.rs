use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

const PITCH: i32 = 2_540_000;
const WIRED: &str = "PCBM_MICRON_MT8JTF12864HZ_A";
const NANO: &str = "PCBM_NVIDIA_JETSON NANO";

fn labels(body: &Drawing) -> Vec<&str> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn card_body_overlays_do_not_duplicate_the_carrier_socket() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cards.tsm");
    for (name, first, total) in [
        ("PCBM_MICRON_MT18KSF1G72HZ", 100_u16, 204),
        ("PCBM_MICRON_MT8JTF12864HZ", 100, 204),
        ("PCBM_MICRON_MTA8ATF1G64HZ", 144, 260),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert!(
            symbol.pins.is_empty()
                && symbol.exclude_from_sim
                && symbol.on_board
                && symbol.include_in_bom
        );
        for (unit, range) in [(1, 1..=first), (2, first + 1..=total)] {
            let (_, standard) = probe_unit(item, unit, 1, &[], &saved)?;
            let (_, iec) = probe_unit(item, unit, 2, &[], &saved)?;
            assert!(standard.pins.is_empty() && iec.pins.is_empty());
            let signals = labels(&standard);
            let diagram = labels(&iec);
            assert_eq!(signals.len(), range.len());
            let mut expected: Vec<_> = range.map(|i| i.to_string()).collect();
            for signal in signals {
                expected.push(signal.to_owned());
            }
            assert_eq!(diagram.len(), expected.len() + 1);
            let mut actual = diagram
                .into_iter()
                .filter(|s| !s.contains(" GB "))
                .collect::<Vec<_>>();
            expected.sort_unstable();
            actual.sort_unstable();
            assert_eq!(actual, expected, "{name} unit {unit}");
        }
    }
    Ok(())
}

#[test]
fn ddr3_card_keeps_204_wire_sites_and_distinguishes_unused_pins() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ddr3.tsm");
    let card = find(&items, WIRED)?;
    for (unit, range) in [(1, 1_u16..=100), (2, 101..=204)] {
        let (ends, a) = probe_unit(card, unit, 1, &[], &saved)?;
        let (other, b) = probe_unit(card, unit, 2, &[], &saved)?;
        assert_eq!(ends, other);
        assert_eq!(a.pins, b.pins);
        assert_eq!(b.pins.len(), range.len());
        for pad in range {
            let id = pad.to_string();
            let pin = b.terminal(&id).ok_or("lost memory contact")?;
            let right = pad.is_multiple_of(2);
            let row = i32::from(pad.div_ceil(2))
                + match pad {
                    1..=72 => 0,
                    73..=100 => 2,
                    _ => -50,
                };
            assert_eq!(
                pin.position_nm,
                [if right { 12 * PITCH } else { -2 * PITCH }, -row * PITCH]
            );
            assert_eq!(pin.angle, if right { 180 } else { 0 });
            assert_eq!(pin.length_nm, 2 * PITCH);
            assert_eq!(pin.shape, "line");
            match pad {
                62 => check(&b, &id, "DQS3#", "bidirectional")?,
                64 => check(&b, &id, "DQS3", "bidirectional")?,
                74 | 77 | 78 | 80 | 120 | 121 | 122 | 125 => check(&b, &id, "NC", "no_connect")?,
                198 => check(&b, &id, "NF", "passive")?,
                _ => assert_ne!(pin.electrical, "no_connect"),
            }
        }
    }
    Ok(())
}

#[test]
fn jetson_nano_only_exposes_two_carrier_mounts_for_explicit_grounding() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("nano.tsm");
    let item = find(&items, NANO)?;
    let mut seen = std::collections::BTreeSet::new();
    for (unit, count) in (1_u16..).zip([31, 30, 34, 25, 30, 33, 77]) {
        let (ends, standard) = probe_unit(item, unit, 1, &[], &saved)?;
        let (other, iec) = probe_unit(item, unit, 2, &[], &saved)?;
        assert_eq!(ends, other);
        assert_eq!(standard.pins, iec.pins);
        assert_eq!(iec.pins.len(), if unit == 7 { 2 } else { 0 });
        assert!(iec.bonds.is_empty() && iec.supplies.is_empty());
        assert!(labels(&standard).contains(&"Jetson Nano System-on-Module"));
        let all = labels(&iec);
        let positions = all
            .iter()
            .filter_map(|s| s.parse::<u16>().ok())
            .collect::<Vec<_>>();
        assert_eq!(positions.len(), count);
        seen.extend(positions);
        if unit == 7 {
            for (id, row) in [("MEC1", 85), ("MEC2", 87)] {
                check(&iec, id, "GND", "passive")?;
                let pin = iec.terminal(id).ok_or("missing mounting pad")?;
                assert_eq!(pin.position_nm, [-3 * PITCH, -row * PITCH]);
                assert_eq!(pin.shape, "line");
                assert!(!pin.hidden);
            }
        }
    }
    assert_eq!(seen, (1..=260).collect());
    Ok(())
}
