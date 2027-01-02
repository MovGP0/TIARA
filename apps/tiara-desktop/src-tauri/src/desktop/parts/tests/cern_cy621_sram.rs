use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Package top views in ascending lead order, or A1..H6 for VFBGA.
// A slash denotes active low. Sources are Cypress 001-92847 fig. 6,
// 38-05445 fig. 2, 38-05446 and 002-24706 fig. 2, 002-20054 figs. 4–5,
// and 002-24731 fig. 1. In particular C6 is IO2 on both VFBGAs.
const G147: &str = "A4 A3 A2 A1 A0 /CE IO0 IO1 IO2 IO3 VCC VSS IO4 IO5 IO6 IO7 /WE \
    A17 A16 A15 A14 A13 A12 A11 A10 A9 A8 ERR IO8 IO9 IO10 IO11 VCC VSS IO12 IO13 IO14 IO15 /BLE /BHE /OE A7 A6 A5";
const E157: &str = "A4 A3 A2 A1 A0 /CE IO0 IO1 IO2 IO3 VCC VSS IO4 IO5 IO6 IO7 /WE \
    A18 A17 A16 A15 A14 A13 A12 A11 A10 A9 A8 IO8 IO9 IO10 IO11 VCC VSS IO12 IO13 IO14 IO15 /BLE /BHE /OE A7 A6 A5";
const E167: &str = "A15 A14 A13 A12 A11 A10 A9 A8 A19 NC /WE CE2 NC /BHE /BLE A18 A17 A7 A6 A5 A4 A3 A2 A1 A0 \
    /CE1 VSS /OE IO0 IO8 IO1 IO9 IO2 IO10 IO3 IO11 VCC IO4 IO12 IO5 IO13 IO6 IO14 IO7 IO15 VSS /BYTE A16";
const G167: &str = "A15 A14 A13 A12 A11 A10 A9 A8 A19 NC /WE CE2 ERR /BHE /BLE A18 A17 A7 A6 A5 A4 A3 A2 A1 A0 \
    /CE1 VSS /OE IO0 IO8 IO1 IO9 IO2 IO10 IO3 IO11 VCC IO4 IO12 IO5 IO13 IO6 IO14 IO7 IO15 VSS /BYTE A16";
const G167_BGA: &str = "/BLE /OE A0 A1 A2 CE2 IO8 /BHE A3 A4 /CE1 IO0 IO9 IO10 A5 A6 IO1 IO2 VSS IO11 A17 A7 IO3 VCC \
    VCC IO12 ERR A16 IO4 VSS IO14 IO13 A14 A15 IO5 IO6 IO15 A19 A12 A13 /WE IO7 A18 A8 A9 A10 A11 NC";
const G187: &str = "/BLE /OE A0 A1 A2 CE2 IO8 /BHE A3 A4 /CE1 IO0 IO9 IO10 A5 A6 IO1 IO2 VSS IO11 A17 A7 IO3 VCC \
    VCC IO12 A21 A16 IO4 VSS IO14 IO13 A14 A15 IO5 IO6 IO15 A19 A12 A13 /WE IO7 A18 A8 A9 A10 A11 A20";

fn verify_package(body: &Drawing, order: &str, signals: &[&str]) -> Result<(), String> {
    assert_eq!(body.pins.len(), signals.len());
    for (i, entry) in signals.iter().enumerate() {
        let pad = if matches!(order, G167_BGA | G187) {
            format!("{}{}", char::from(b"ABCDEFGH"[i / 6]), i % 6 + 1)
        } else {
            (i + 1).to_string()
        };
        let name = entry.trim_start_matches('/');
        let role = match name {
            "VCC" | "VSS" => "power_in",
            "NC" | "NU" => "no_connect",
            "ERR" => "tri_state",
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
fn cern_cy621_sram_keeps_vfbga_data_bits_and_tsop_byte_modes() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cy621-sram.tsm");
    for (name, order, words) in [
        ("CY62147GE30-45ZSXI", G147, "256k"),
        ("CY62157EV30LL-45ZSXI", E157, "512k"),
        ("CY62167EV30LL-45Z", E167, "1M"),
        ("CY62167GE", G167, "1M"),
        ("CY62167GE30-45BVXI", G167_BGA, "1M"),
        ("CY62187G30-55BA", G187, "4M"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let dual_width = matches!(order, E167 | G167);
        for byte in [false, true] {
            if byte && !dual_width {
                continue;
            }
            let mut selected = Vec::new();
            let mut signals: Vec<_> = order.split_ascii_whitespace().collect();
            if byte {
                // Both EV30 grades require CMOS levels on BHE and BLE for standby.
                // GE30 permits these two inputs to float when BYTE is tied low.
                let extra: &[usize] = if order == G167 { &[14, 15] } else { &[] };
                for pad in [30, 32, 34, 36, 39, 41, 43, 45]
                    .into_iter()
                    .chain(extra.iter().copied())
                {
                    signals[pad - 1] = if pad == 45 { "A20" } else { "NU" };
                    selected.push((pad.to_string(), 1));
                }
            }
            let (wires, standard) = probe_groups(item, 1, 1, &selected, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, &selected, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            verify_package(&standard, order, &signals)?;
            verify_package(&iec, order, &signals)?;
            let marks = labels(&iec);
            let suffix = if dual_width { " / 2M × 8" } else { "" };
            let title = format!("RAM {words} × 16{suffix}");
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
            for mark in ["+A20", "2M−1", "(45)", "G4 [×16]", "G5 [×16]"] {
                assert_eq!(marks.contains(&mark), dual_width, "{name} {mark}");
            }
        }
    }
    Ok(())
}
