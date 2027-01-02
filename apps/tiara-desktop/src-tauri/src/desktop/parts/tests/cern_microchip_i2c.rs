use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Microchip DS22187E and DS20002266H, Table 3-1 in each data sheet.
// Package order is independent of the VOUT and oscillator drawing order.
const DAC: &[(&str, &str, &str)] = &[
    ("VDD", "power_in", "line"),
    ("SCL", "input", "clock"),
    ("SDA", "bidirectional", "line"),
    ("LDAC", "input", "inverted"),
    ("RDY/~{BSY}", "open_collector", "line"),
    ("VOUTA", "output", "line"),
    ("VOUTB", "output", "line"),
    ("VOUTC", "output", "line"),
    ("VOUTD", "output", "line"),
    ("VSS", "power_in", "line"),
];
const RTC: &[(&str, &str, &str)] = &[
    ("X1", "input", "line"),
    ("X2", "output", "line"),
    ("VBAT", "power_in", "line"),
    ("VSS", "power_in", "line"),
    ("SDA", "bidirectional", "line"),
    ("SCL", "input", "clock"),
    ("MFP", "open_collector", "line"),
    ("VCC", "power_in", "line"),
];

fn verify_package(body: &Drawing, order: &[(&str, &str, &str)]) -> Result<(), String> {
    assert_eq!(body.pins.len(), order.len());
    for (i, &(signal, role, shape)) in order.iter().enumerate() {
        let pad = (i + 1).to_string();
        check(body, &pad, signal, role)?;
        let terminal = body.terminal(&pad).ok_or("lost Microchip pin")?;
        assert_eq!(terminal.shape, shape, "{pad} {signal}");
        assert_eq!(terminal.length_nm, 5_080_000);
        assert!(!terminal.hidden);
    }
    Ok(())
}

#[test]
fn cern_microchip_i2c_preserves_dac_and_clock_functions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("microchip-i2c.tsm");
    for (name, order, prefix, details, marks) in [
        (
            "MCP4728",
            DAC,
            "TFC",
            ["quad 12-bit I2C DAC", "reprogrammable address", "MSOP-10"],
            ["DAC", "4 × 12 bit", "EEPROM", "2.7–5.5 V"],
        ),
        (
            "MCP79410",
            RTC,
            "BKA",
            ["real-time clock", "unprogrammed protected EEPROM", "SOIC-8"],
            ["RTC", "32.768 kHz", "64 B SRAM", "128 B EEPROM"],
        ),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some(prefix), "{name}");
        // CERN uses KiCad 9 body names. The placement reference identifies the IEC view.
        assert_eq!(symbol.body_styles, ["Standard", "Alternate"]);
        let description = symbol.field("Description");
        for detail in details {
            assert!(description.contains(detail), "{name} {detail}");
        }
        let mut original = None;
        for (style, reference) in [(1, "IC1".to_owned()), (2, format!("{prefix}1"))] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order)?;
            if let Some(expected) = &original {
                assert_eq!(&wires, expected, "{name}");
                let present = labels(&body);
                assert_eq!(present.contains(&"BACKUP"), name == "MCP79410");
                for mark in marks.into_iter().chain(["I²C"]) {
                    assert!(present.contains(&mark), "{name} {mark}");
                }
            } else {
                original = Some(wires);
            }
        }
    }
    Ok(())
}
