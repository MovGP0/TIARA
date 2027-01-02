use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Renesas pin diagrams in lead order (ball order A1..H6 for BG).
// REJ03C0101-0400Z pp. 2-3, R10DS0283EJ0100 p. 2, REJ03C0368-0100 p. 2,
// R10DS0252EJ0201 p. 2. A leading slash denotes an active-low input.
const BG: &str = "/LB /OE A0 A1 A2 CS2 DQ15 /UB A3 A4 /CS1 DQ0 DQ13 DQ14 A5 A6 DQ1 DQ2 VSS DQ12 A17 A7 DQ3 VCC \
    VCC DQ11 VSS/NC A16 DQ4 VSS DQ10 DQ9 A14 A15 DQ6 DQ5 DQ8 A19 A12 A13 /WE DQ7 A18 A8 A9 A10 A11 NC";
const SA: &str = "A15 A14 A13 A12 A11 A10 A9 A8 A19 NC /WE CS2 NC /UB /LB A18 A17 A7 A6 A5 A4 A3 A2 A1 A0 \
    /CS1 VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11 VCC DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15 VSS /BYTE A16";
const SD: &str = "A15 A14 A13 A12 A11 A10 A9 A8 A19 /CS1 /WE NC NC VCC CS2 NC NC A18 A17 A7 A6 A5 A4 A3 A2 A1 A0 \
    NC VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11 NC DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15 /LB VSS /UB /BYTE A16";
const RW: &str = "A0 A1 A2 A3 A4 /CS IO1 IO2 IO3 IO4 VCC VSS IO5 IO6 IO7 IO8 /WE A5 A6 A7 A8 A9 \
    A10 A11 A12 A13 A14 NC IO9 IO10 IO11 IO12 VCC VSS IO13 IO14 IO15 IO16 /LB /UB /OE A15 A16 A17";
const WV: &str = "A15 A14 A13 A12 A11 A10 A9 A8 A19 A20 /WE CS2 A21 /UB /LB A18 A17 A7 A6 A5 A4 A3 A2 A1 A0 \
    /CS1 VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11 VCC DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15 VSS /BYTE A16";
const ML: &str = "A15 A14 A13 A12 A11 A10 A9 A8 NC NC /WE CS2 NC /UB /LB A18 A17 A7 A6 A5 A4 A3 A2 A1 A0 \
    /CS1 VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11 VCC DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15 VSS /BYTE A16";

fn verify_package(body: &Drawing, order: &str, signals: &[&str]) -> Result<(), String> {
    assert_eq!(body.pins.len(), signals.len());
    for (i, entry) in signals.iter().enumerate() {
        let pad = if order == BG {
            format!("{}{}", char::from(b"ABCDEFGH"[i / 6]), i % 6 + 1)
        } else {
            (i + 1).to_string()
        };
        let name = entry.trim_start_matches('/');
        let role = match name {
            "VCC" | "VSS" => "power_in",
            "VSS/NC" | "Z" => "passive",
            "NC" => "no_connect",
            data if data.starts_with("IO") || data.starts_with("DQ") => "bidirectional",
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
fn cern_renesas_sram_keeps_byte_address_below_a0_and_bg_word_only() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("renesas-sram.tsm");
    for (name, order, words, bytes) in [
        ("R1LV1616RBG-7SI#B0", BG, "1M", None),
        ("R1LV1616RSA-7SI#B0", SA, "1M", Some("2M")),
        ("R1LV1616RSD-7SI#B0", SD, "1M", Some("2M")),
        ("R1RW0416DSB", RW, "256k", None),
        ("R1WV6416RSA", WV, "4M", Some("8M")),
        ("RMLV0816BGSA-4S2", ML, "512k", Some("1M")),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert_eq!(description.contains("Obsolete"), order != ML, "{name}");
        if order == RW {
            assert!(description.contains("R1RW0416DSB-0PI#D0"));
        }
        if order == BG {
            assert!(!description.contains("x 8"));
        }
        for byte in [false, true] {
            if byte && bytes.is_none() {
                continue;
            }
            let mut selected = Vec::new();
            let mut signals = order.split_ascii_whitespace().collect::<Vec<_>>();
            if byte {
                // The upper bus floats apart from the least significant address input.
                let pads = if order == SD {
                    [32, 34, 36, 38, 41, 43, 45, 47]
                } else {
                    [30, 32, 34, 36, 39, 41, 43, 45]
                };
                for (i, pad) in pads.into_iter().enumerate() {
                    assert_eq!(signals[pad - 1], format!("DQ{}", i + 8));
                    signals[pad - 1] = if i == 7 { "A-1" } else { "Z" };
                    selected.push((pad.to_string(), 1));
                }
            }
            let (wires, standard) = probe_groups(item, 1, 1, &selected, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, &selected, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            verify_package(&standard, order, &signals)?;
            verify_package(&iec, order, &signals)?;
            let marks = labels(&iec);
            let suffix = bytes.map_or_else(String::new, |depth| format!(" / {depth} × 8"));
            let title = format!("RAM {words} × 16{suffix}");
            if let Some(depth) = bytes {
                assert_eq!(marks.iter().filter(|x| **x == "Z").count(), 7);
                assert_eq!(marks.iter().filter(|x| **x == "DQ0–7").count(), 2);
                assert!(marks.contains(&format!("{depth}−1").as_str()));
                assert!(marks.contains(&if order == SD { "(47)" } else { "(45)" }));
            }
            let limit = format!("{words}−1");
            for mark in [
                title.as_str(),
                limit.as_str(),
                "G3",
                "3C1/G2",
                "~{2},3EN",
                "A,1D",
                "G4",
                "G5",
            ] {
                assert!(marks.contains(&mark), "{name} {mark}");
            }
            assert_eq!(marks.contains(&"&"), order != RW);
            assert_eq!(marks.contains(&"A-1"), bytes.is_some());
            assert_eq!(marks.contains(&"LSB"), bytes.is_some());
            let lanes = if order == RW {
                ["IO1–8", "IO9–16"]
            } else {
                ["DQ0–7", "DQ8–15"]
            };
            for lane in lanes {
                assert!(marks.contains(&lane), "{name} {lane}");
            }
        }
    }
    Ok(())
}
