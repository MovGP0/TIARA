use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Micron 2, 4 and 8 Gbit DDR3(L) diagrams, viewed from the top.
// Each row skips columns 4–6. Leading slash denotes native inversion.
const BYTE: &str = "VSS VDD NC NF/~{TDQS} VSS VDD
 VSS VSSQ DQ0 DM/TDQS VSSQ VDDQ
 VDDQ DQ2 DQS DQ1 DQ3 VSSQ
 VSSQ DQ6 ~{DQS} VDD VSS VSSQ
 VREFDQ VDDQ DQ4 DQ7 DQ5 VDDQ
 NC VSS /RAS CK VSS NC
 ODT VDD /CAS ~{CK} VDD CKE
 NC /CS /WE A10/AP ZQ NC
 VSS BA0 BA2 A15 VREFCA VSS
 VDD A3 A0 A12/~{BC} BA1 VDD
 VSS A5 A2 A1 A4 VSS
 VDD A7 A9 A11 A6 VDD
 VSS /RESET A13 A14 A8 VSS";
const WORD: &str = "VDDQ DQ13 DQ15 DQ12 VDDQ VSS
 VSSQ VDD VSS ~{UDQS} DQ14 VSSQ
 VDDQ DQ11 DQ9 UDQS DQ10 VDDQ
 VSSQ VDDQ UDM DQ8 VSSQ VDD
 VSS VSSQ DQ0 LDM VSSQ VDDQ
 VDDQ DQ2 LDQS DQ1 DQ3 VSSQ
 VSSQ DQ6 ~{LDQS} VDD VSS VSSQ
 VREFDQ VDDQ DQ4 DQ7 DQ5 VDDQ
 NC VSS /RAS CK VSS NC
 ODT VDD /CAS ~{CK} VDD CKE
 NC /CS /WE A10/AP ZQ NC
 VSS BA0 BA2 NC VREFCA VSS
 VDD A3 A0 A12/~{BC} BA1 VDD
 VSS A5 A2 A1 A4 VSS
 VDD A7 A9 A11 A6 VDD
 VSS /RESET A13 NC A8 VSS";

fn verify_package(body: &Drawing, order: &str, address_bits: u8) -> Result<(), String> {
    let signals = order.split_whitespace();
    assert_eq!(body.pins.len(), signals.clone().count());
    for (i, base) in signals.enumerate() {
        let row = "ABCDEFGHJKLMNPRT".chars().nth(i / 6).ok_or("row")?;
        let col = [1, 2, 3, 7, 8, 9][i % 6];
        let pad = format!("{row}{col}");
        let token = match (order, address_bits, pad.as_str()) {
            (WORD, 15 | 16, "T7") => "A14",
            (WORD, 16, "M7") => "A15",
            _ => base,
        };
        let name = token.trim_start_matches('/');
        let role = match name {
            "VDD" | "VSS" | "VDDQ" | "VSSQ" | "VREFDQ" | "VREFCA" => "power_in",
            "NF/~{TDQS}" => "output",
            "ZQ" => "passive",
            "NC" => "no_connect",
            s if s.contains("DQ") => "bidirectional",
            _ => "input",
        };
        let shape = match name {
            "CK" | "~{CK}" => "clock",
            _ if token.starts_with('/') => "inverted",
            _ => "line",
        };
        check(body, &pad, name, role)?;
        let pin = body.terminal(&pad).ok_or("lost memory terminal")?;
        assert_eq!(pin.shape, shape, "{pad}");
        assert_eq!(pin.length_nm, 5_080_000);
        assert!(!pin.hidden);
    }
    Ok(())
}

type Device = (&'static str, &'static str, u8, &'static str, &'static str);
const DEVICES: [Device; 7] = [
    ("MT41J128M16HA", WORD, 14, "128M × 16", "1333 CL9"),
    ("MT41J128M16JT", WORD, 14, "128M × 16", "1600 CL11"),
    (
        "MT41K256M16HA-125IT{colon}E",
        WORD,
        15,
        "256M × 16",
        "1600 CL11",
    ),
    (
        "MT41K256M16HA-125{colon}E",
        WORD,
        15,
        "256M × 16",
        "1600 CL11",
    ),
    (
        "MT41K256M16TW-107{colon}P",
        WORD,
        15,
        "256M × 16",
        "1866 CL13",
    ),
    (
        "MT41K512M16HA-125{colon}E",
        WORD,
        16,
        "512M × 16",
        "1600 CL11",
    ),
    (
        "MT41K512M8DA-107{colon}P",
        BYTE,
        16,
        "512M × 8",
        "1866 CL13",
    ),
];

#[test]
fn cern_ddr3_preserves_row_bits_and_supply_pins() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ddr3.tsm");
    for (name, order, bits, org, speed) in DEVICES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        let (header, voltage) = if name.starts_with("MT41J") {
            ("DDR3 SDRAM", "1.5 V")
        } else {
            ("DDR3L SDRAM", "1.35 V")
        };
        let grade = if name.contains("IT{colon}") {
            "Industrial"
        } else {
            "Commercial"
        };
        assert_eq!(
            desc.contains("die revision unconfirmed"),
            name == "MT41K512M16HA-125{colon}E"
        );
        for detail in [speed, grade, voltage] {
            assert!(desc.contains(detail), "{name} {detail}");
        }
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "CFA1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order, bits)?;
            if let Some(expected) = &original {
                assert_eq!(&wires, expected, "{name}");
                let present = labels(&body);
                for mark in [org, header, "BANK"] {
                    assert!(present.contains(&mark), "{name} {mark}");
                }
            } else {
                original = Some(wires);
            }
        }
    }
    Ok(())
}
