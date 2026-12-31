use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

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
fn sensor_radio_and_converter_styles_retain_all_carrier_contacts() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("modules.tsm");
    for (name, count, legend) in [
        ("DHT11", 4, "%RH"),
        ("GY-302", 5, "lx"),
        ("HC-05", 6, "UART"),
        ("FLEX_BMR450", 13, "PoL"),
        ("SYNQOR_IQ65033QMA10", 18, "ATCA"),
        ("SILVERTEL_AG5800", 25, "PoE"),
        ("SILVERTEL_AG5810", 19, "PoE"),
    ] {
        let item = find(&items, &format!("PCBM_{name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        let (ends, a) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(ends, other);
        assert_eq!(a.pins, b.pins);
        assert_eq!(b.pins.len(), count, "{name}");
        assert_eq!(labels(&a), labels(&b));
        assert!(labels(&b).contains(&legend));
        if name.starts_with("SILVERTEL") {
            for n in 1..=4 {
                check(&b, &format!("MECH{n}"), "MECH", "passive")?;
            }
            for n in 1..=if count == 25 { 4 } else { 2 } {
                check(&b, &format!("HP{n}"), "HEAT_PAD", "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn sensor_and_power_interfaces_use_native_clock_and_inversion_styles() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("signals.tsm");
    for (name, expected) in [
        (
            "DHT11",
            &[
                ("2", "DATA", "bidirectional", "line"),
                ("3", "NC", "no_connect", "line"),
            ][..],
        ),
        (
            "GY-302",
            &[
                ("3", "SCL", "input", "clock"),
                ("5", "ADDR", "input", "line"),
            ],
        ),
        (
            "HC-05",
            &[
                ("1", "EN/KEY", "input", "line"),
                ("6", "STATE", "output", "line"),
            ],
        ),
        (
            "FLEX_BMR450",
            &[
                ("1A", "VIN", "power_in", "line"),
                ("3A", "VOUT", "power_out", "line"),
                ("6A", "SCL", "bidirectional", "clock"),
                ("8A", "SALERT", "open_collector", "inverted"),
            ],
        ),
        (
            "SYNQOR_IQ65033QMA10",
            &[
                ("12", "I2C_CLK", "bidirectional", "clock"),
                ("14", "ALARM", "open_collector", "line"),
                ("13", "LOGIC_GND", "power_out", "line"),
            ],
        ),
        (
            "SILVERTEL_AG5800",
            &[
                ("6", "PoH_En", "input", "inverted"),
                ("9", "VOUT2", "power_out", "line"),
                ("13", "VOUT1", "power_out", "line"),
                ("14", "VOUT1", "passive", "line"),
            ],
        ),
        (
            "SILVERTEL_AG5810",
            &[
                ("3", "TYP2-Det", "open_collector", "inverted"),
                ("7", "VOUT1", "power_out", "line"),
                ("10", "VOUT2", "power_out", "line"),
            ],
        ),
    ] {
        let item = find(&items, &format!("PCBM_{name}"))?;
        let (_, b) = probe_unit(item, 1, 2, &[], &saved)?;
        for &(pad, signal, role, shape) in expected {
            check(&b, pad, signal, role)?;
            assert_eq!(b.terminal(pad).ok_or("lost module contact")?.shape, shape);
        }
    }
    Ok(())
}
