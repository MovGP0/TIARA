use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Micron top views. Slash marks an active-low command, not the
// complementary leg of a differential clock or data strobe.
const TSOP:&str="VDD NF VDDQ NC DQ0 VSSQ NC NF VDDQ NC DQ1 VSSQ NC NC VDDQ NC A13 VDD DNU NC /WE /CAS /RAS /CS NC BA0 BA1 A10/AP A0 A1 A2 A3 VDD
 VSS A4 A5 A6 A7 A8 A9 A11 A12 NC CKE CK ~{CK} DM VSS VREF DNU DQS VSSQ NC NC VDDQ DQ2 NC VSSQ NF NC VDDQ DQ3 NC VSSQ NF VSS";
const BYTE: &str = "VDD ~{RDQS}/NU VSS VSSQ ~{DQS}/NU VDDQ
 DQ6 VSSQ DM/RDQS DQS VSSQ DQ7
 VDDQ DQ1 VDDQ VDDQ DQ0 VDDQ
 DQ4 VSSQ DQ3 DQ2 VSSQ DQ5
 VDDL VREF VSS VSSDL CK VDD
 - CKE /WE /RAS ~{CK} ODT
 BA2 BA0 BA1 /CAS /CS -
 - A10 A1 A2 A0 VDD
 VSS A3 A5 A6 A4 -
 - A7 A9 A11 A8 VSS
 VDD A12 A14 RFU A13 -";
const WORD: &str = "VDD NC VSS VSSQ ~{UDQS}/NU VDDQ
 DQ14 VSSQ UDM UDQS VSSQ DQ15
 VDDQ DQ9 VDDQ VDDQ DQ8 VDDQ
 DQ12 VSSQ DQ11 DQ10 VSSQ DQ13
 VDD NC VSS VSSQ ~{LDQS}/NU VDDQ
 DQ6 VSSQ LDM LDQS VSSQ DQ7
 VDDQ DQ1 VDDQ VDDQ DQ0 VDDQ
 DQ4 VSSQ DQ3 DQ2 VSSQ DQ5
 VDDL VREF VSS VSSDL CK VDD
 - CKE /WE /RAS ~{CK} ODT
 BA2 BA0 BA1 /CAS /CS -
 - A10 A1 A2 A0 VDD
 VSS A3 A5 A6 A4 -
 - A7 A9 A11 A8 VSS
 VDD A12 RFU RFU A13 -";

fn verify_package(body: &Drawing, order: &str, density_mbit: u16) -> Result<(), String> {
    let signals = order.split_whitespace();
    assert_eq!(
        body.pins.len(),
        signals.clone().filter(|s| *s != "-").count()
    );
    for (i, base) in signals.enumerate() {
        if base == "-" {
            continue;
        }
        let pad = if order == TSOP {
            (i + 1).to_string()
        } else {
            let row = "ABCDEFGHJKLMNPR".chars().nth(i / 6).ok_or("row")?;
            let col = [1, 2, 3, 7, 8, 9][i % 6];
            format!("{row}{col}")
        };
        let token = match (density_mbit, pad.as_str()) {
            (256 | 512, "L1") | (256 | 512 | 1024, "R8") => "RFU",
            _ => base,
        };
        let name = token.trim_start_matches('/');
        let role = match name {
            "VDD" | "VSS" | "VDDQ" | "VSSQ" | "VREF" | "VDDL" | "VSSDL" => "power_in",
            "~{RDQS}/NU" => "output",
            "NC" | "RFU" | "DNU" | "NF" => "no_connect",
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

type Device = (&'static str, &'static str, u16, &'static str, &'static str);
const DEVICES: [Device; 6] = [
    (
        "MT46V256M4P-75{colon}A",
        TSOP,
        1024,
        "256M × 4",
        "266 CL2.5",
    ),
    ("MT47H128M16RT", WORD, 2048, "128M × 16", "800 CL5"),
    ("MT47H16M16BG", WORD, 256, "16M × 16", "667 CL5"),
    ("MT47H256M8EB", BYTE, 2048, "256M × 8", "800 CL5"),
    ("MT47H32M16HR", WORD, 512, "32M × 16", "800 CL5"),
    ("MT47H64M16HR", WORD, 1024, "64M × 16", "667 CL5"),
];

#[test]
fn cern_ddr_maps_micron_packages_in_both_styles() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ddr.tsm");
    for (name, order, density_mbit, org, speed) in DEVICES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        let (header, voltage) = if order == TSOP {
            ("DDR SDRAM", "2.5 V")
        } else {
            ("DDR2 SDRAM", "1.8 V")
        };
        assert_eq!(
            desc.contains("die revision unconfirmed"),
            name == "MT47H256M8EB"
        );
        for detail in [speed, voltage] {
            assert!(desc.contains(detail), "{name} {detail}");
        }
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "CFA1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order, density_mbit)?;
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
