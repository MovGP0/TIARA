use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Top views in lead order. A slash denotes active low. Sources are Alliance
// AS7C34098A v2.1 p. 1, Cypress 38-05609 fig. 1, 001-95412 fig. 2,
// 38-05256 p. 2, 001-08350 fig. 1, 38-05255 fig. 1 and 001-64292 fig. 1.
// Only the two AV33 packages explicitly allow tying DNU (40) to VSS.
const ALLIANCE: &str = "A0 A1 A2 A3 A4 /CE IO1 IO2 IO3 IO4 VCC GND IO5 IO6 IO7 IO8 /WE A5 A6 A7 A8 A9 \
    A10 A11 A12 A13 A14 NC IO9 IO10 IO11 IO12 VCC GND IO13 IO14 IO15 IO16 /LB /UB /OE A15 A16 A17";
const C1011: &str = "A4 A3 A2 A1 A0 /CE IO0 IO1 IO2 IO3 VCC VSS IO4 IO5 IO6 IO7 /WE A16 A15 A14 A13 A12 \
    NC A11 A10 A9 A8 NC IO8 IO9 IO10 IO11 VCC VSS IO12 IO13 IO14 IO15 /BLE /BHE /OE A7 A6 A5";
const C1049: &str = "NC NC A0 A1 A2 A3 A4 /CE IO0 IO1 VCC VSS IO2 IO3 /WE A5 A6 A7 A8 A9 NC NC \
    NC NC NC A10 A11 A12 A13 A14 IO4 IO5 VCC VSS IO6 IO7 /OE A15 A16 A17 A18 NC NC NC";
const C1061_AV: &str = "IO12 VCC IO13 IO14 VSS IO15 A4 A3 A2 A1 A0 /BHE /CE1 VCC /WE CE2 A19 A18 A17 A16 A15 IO0 VCC IO1 IO2 VSS IO3 \
    IO4 VCC IO5 IO6 VSS IO7 A14 A13 A12 A11 A10 /BLE DNU VSS /OE NC A9 A8 A7 A6 A5 IO8 VCC IO9 IO10 VSS IO11";
const C1061_DV: &str = "IO12 VCC IO13 IO14 VSS IO15 A4 A3 A2 A1 A0 /BHE /CE1 VCC /WE CE2 A19 A18 A17 A16 A15 IO0 VCC IO1 IO2 VSS IO3 \
    IO4 VCC IO5 IO6 VSS IO7 A14 A13 A12 A11 A10 /BLE NC VSS /OE NC A9 A8 A7 A6 A5 IO8 VCC IO9 IO10 VSS IO11";
const C1069: &str = "NC VCC NC IO6 VSS IO7 A4 A3 A2 A1 A0 NC /CE1 VCC /WE CE2 A19 A18 A17 A16 A15 IO0 VCC IO1 NC VSS NC \
    NC VCC NC IO2 VSS IO3 A14 A13 A12 A11 A10 A20 DNU VSS /OE NC A9 A8 A7 A6 A5 IO4 VCC IO5 NC VSS NC";
const RADSTOP: &str = "A0 A1 A2 A3 A4 /CE IO0 IO1 VCC GND IO2 IO3 /WE A5 A6 A7 A8 A9 \
    DNU A10 A11 A12 A13 A14 IO4 IO5 VCC GND IO6 IO7 /OE A15 A16 A17 A18 NC";

fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    let signals = order.split_ascii_whitespace().collect::<Vec<_>>();
    assert_eq!(body.pins.len(), signals.len());
    for (i, entry) in signals.iter().enumerate() {
        let pad = (i + 1).to_string();
        let name = entry.trim_start_matches('/');
        let role = match name {
            "VCC" | "VSS" | "GND" => "power_in",
            "DNU" if pad == "40" => "passive",
            "NC" | "DNU" => "no_connect",
            data if data.starts_with("IO") => "bidirectional",
            _ => "input",
        };
        check(body, &pad, name, role)?;
        let pin = body.terminal(&pad).ok_or("lost SRAM terminal")?;
        assert_eq!(
            pin.shape,
            if entry.starts_with('/') {
                "inverted"
            } else {
                "line"
            },
            "{pad} {name}"
        );
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
    }
    Ok(())
}

#[test]
fn cern_fast_sram_retains_byte_lanes_and_distinct_dnu_rules() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("fast-sram.tsm");
    for (name, order, words, width) in [
        ("AS7C34098A-10TCN", ALLIANCE, "256k", 16),
        ("CY7C1011DV33-10ZSXIT", C1011, "128k", 16),
        ("CY7C1049G30-10ZSXI", C1049, "512k", 8),
        ("CY7C1061AV33-xxZ", C1061_AV, "1M", 16),
        ("CY7C1061DV18-15ZSXI", C1061_DV, "1M", 16),
        ("CY7C1069AV33-xxZ", C1069, "2M", 8),
        ("CYRS1049DV33", RADSTOP, "512k", 8),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        let retired = match order {
            C1011 => Some("CY7C1011DV33-10ZSXIT"),
            C1061_AV => Some("CY7C1061AV33-10ZXI"),
            C1061_DV => Some("CY7C1061DV18-15ZSXI"),
            C1069 => Some("CY7C1069AV33-10ZXC"),
            _ => None,
        };
        assert_eq!(
            description.contains("Obsolete"),
            retired.is_some(),
            "{name}"
        );
        if let Some(code) = retired {
            assert!(description.contains(code), "{name}");
            assert!(!description.contains("CY7C1061AV33-12ZXC"));
        }
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, order)?;
        verify_package(&iec, order)?;
        let marks = labels(&iec);
        let title = format!("RAM {words} × {width}");
        let limit = format!("{words}−1");
        for mark in [
            title.as_str(),
            limit.as_str(),
            "G3",
            "3C1/G2",
            "~{2},3EN",
            "A,1D",
        ] {
            assert!(marks.contains(&mark), "{name} {mark}");
        }
        assert_eq!(marks.contains(&"&"), order.contains("CE2"));
        for mark in ["G4", "G5"] {
            assert_eq!(marks.contains(&mark), width == 16);
        }
        if width == 16 {
            let lanes = if order == ALLIANCE {
                ["IO1–8", "IO9–16"]
            } else {
                ["IO0–7", "IO8–15"]
            };
            for lane in lanes {
                assert!(marks.contains(&lane), "{name} {lane}");
            }
        }
    }
    Ok(())
}
