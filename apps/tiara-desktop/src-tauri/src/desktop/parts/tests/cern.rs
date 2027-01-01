use super::{
    Fixture,
    wiring::{probe_unit, verify_wired_styles},
};
use super::{Item, files};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

pub(super) fn labels(body: &Drawing) -> Vec<&str> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

pub(super) fn library(name: &str) -> Result<Vec<Item>, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib")
        .join(format!("{name}.kicad_sym"));
    files::load(&path, None)
}

pub(super) fn find<'a>(items: &'a [Item], name: &str) -> Result<&'a Item, String> {
    items
        .iter()
        .find(|i| i.name == name)
        .ok_or_else(|| name.to_owned())
}

pub(super) fn check(body: &Drawing, number: &str, name: &str, role: &str) -> Result<(), String> {
    let p = body
        .terminal(number)
        .ok_or_else(|| format!("missing {name} contact {number}"))?;
    assert_eq!(
        (p.name.as_str(), p.electrical.as_str()),
        (name, role),
        "pad {number}"
    );
    Ok(())
}

#[test]
fn dip_contacts_are_passive_and_independent_in_both_drawings() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("dip.tsm");
    let items = library("Switches")?;
    for (name, units, count, commons) in [
        ("SW 1x DPST DIP Switch", 1, 4, 0),
        ("SW 4x DPST DIP Switch", 1, 16, 0),
        ("SW 1x SPST DIP Switch", 1, 2, 0),
        ("SW 2x SPST DIP Switch", 1, 4, 0),
        ("SW 3x SPST DIP Switch", 1, 6, 0),
        ("SW 4x SPST DIP Switch", 1, 8, 0),
        ("SW 6x SPST DIP Switch", 1, 12, 0),
        ("SW 8x SPST DIP Switch", 1, 16, 0),
        ("SW 8x SPST DIP Switch (8)", 8, 16, 0),
        ("SW 2x SPDT DIP Switch", 1, 4, 2),
        ("SW 3x SPDT DIP Switch", 1, 6, 3),
        ("SW 4x SPDT DIP Switch", 1, 8, 4),
        ("SW 6x SPDT DIP Switch", 1, 12, 6),
        ("SW 8x SPDT DIP Switch", 1, 16, 8),
        ("SW 8x SPDT DIP Switch(8)", 8, 16, 8),
        ("SW_CTS_204-121ST", 1, 4, 0),
        ("SW_CTS_204-124ST", 1, 16, 0),
        ("SW_CTS_204-124ST_a", 4, 16, 0),
        ("SW_CTS_204-211ST", 1, 4, 0),
        ("SW_CTS_206-125", 1, 20, 0),
        ("SW_CTS_206-125_a", 5, 20, 0),
        ("SW_CUI_DS03-254-08BE", 1, 16, 0),
    ] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let mut pads = Vec::new();
        for unit in 1..=units {
            let body = verify_wired_styles(item, unit, &saved)?;
            for pin in &body.pins {
                assert_eq!(pin.electrical, "passive", "{name} unit {unit}");
                pads.push(pin.number.clone());
            }
            if commons > 0 {
                // NC on a changeover is a usable normally closed contact.
                for pole in if units == 1 { 1..=commons } else { unit..=unit } {
                    check(&body, &format!("C{pole}"), "C", "passive")?;
                    check(&body, &pole.to_string(), "NC", "passive")?;
                    check(&body, &(count + 1 - pole).to_string(), "NO", "passive")?;
                }
            } else if units > 1 {
                let pairs = count / (2 * units);
                for p in (unit - 1) * pairs + 1..=unit * pairs {
                    for n in [p, count + 1 - p] {
                        assert!(body.terminal(&n.to_string()).is_some(), "{name} {unit} {n}");
                    }
                }
            }
        }
        let mut expected: Vec<_> = (1..=count)
            .map(|p| p.to_string())
            .chain((1..=commons).map(|p| format!("C{p}")))
            .collect();
        expected.sort_unstable();
        pads.sort_unstable();
        assert_eq!(pads, expected, "{name}");
    }
    Ok(())
}

#[test]
fn protection_array_variants_keep_channels_separate_from_nc_and_ground() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("protection.tsm");
    let items = library("Diodes")?;
    for (name, prefix, nc) in [
        ("ESD3V3U4ULC", "I/O", ["6", "7", "8", "9"]),
        ("ESD3V3U4ULC [alt]", "I/O", ["6", "7", "8", "9"]),
        ("PUSB3AB4", "CH", ["6", "7", "9", "10"]),
        ("PUSB3AB4 [alt]", "CH", ["6", "7", "9", "10"]),
    ] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let body = verify_wired_styles(item, 1, &saved)?;

        for (index, pad) in ["1", "2", "4", "5"].iter().enumerate() {
            check(
                &body,
                pad,
                &format!("{prefix}{}", index + 1),
                "bidirectional",
            )?;
        }
        check(&body, "3", "GND", "power_in")?;
        for pad in nc {
            check(&body, pad, "NC", "no_connect")?;
        }
        if prefix == "CH" {
            check(&body, "8", "GND", "power_in")?;
        }
        assert_eq!(body.pins.len(), if prefix == "CH" { 10 } else { 9 });
    }
    for (name, anode, cathode) in [
        ("Diode A2C3", "2", "3"),
        ("Diode Schottky A2C3", "2", "3"),
        ("Diode C1A2", "2", "1"),
    ] {
        let item = items.iter().find(|i| i.name == name).ok_or(name)?;
        let (_, body) = probe_unit(item, 1, 1, &[], &saved)?;
        check(&body, anode, "A", "passive")?;
        check(&body, cathode, "C", "passive")?;
    }
    Ok(())
}

#[test]
fn timing_parts_distinguish_disabled_outputs_and_unused_leads() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("timing.tsm");
    let items = library("Crystals & Oscillators")?;
    let find = |name: &str| {
        items
            .iter()
            .find(|i| i.name == name)
            .ok_or_else(|| name.to_owned())
    };
    for model in ["EG-2102CA", "EG-2121CA", "SG5032VAN", "SG7050VEN"] {
        let item = find(&format!("Oscillator EPSON {model}"))?;
        let (_, body) = probe_unit(item, 1, 1, &[], &saved)?;
        check(&body, "1", "OE", "input")?;
        // SG7050VEN allows either open or VCC on pad 2.
        check(
            &body,
            "2",
            "NC",
            if model == "SG7050VEN" {
                "passive"
            } else {
                "no_connect"
            },
        )?;
        check(&body, "3", "GND", "power_in")?;
        check(&body, "4", "OUT", "tri_state")?;
        check(&body, "5", "~{OUT}", "tri_state")?;
        check(&body, "6", "VCC", "power_in")?;
    }
    let body = verify_wired_styles(find("Quartz Crystal 1X 2GND 3X")?, 1, &saved)?;
    check(&body, "1", "X", "passive")?;
    check(&body, "2", "GND", "passive")?;
    check(&body, "3", "X", "passive")?;
    let rtc = verify_wired_styles(find("Quartz Crystal MICRO-CRYSTAL_RV-8803-C7")?, 1, &saved)?;
    check(&rtc, "1", "SDA", "bidirectional")?;
    check(&rtc, "2", "CLKOUT", "tri_state")?;
    check(&rtc, "4", "CLKOE", "input")?;
    check(&rtc, "6", "~{INT}", "open_collector")?;
    check(&rtc, "7", "EVI", "input")?;
    check(&rtc, "8", "SCL", "input")?;
    Ok(())
}
