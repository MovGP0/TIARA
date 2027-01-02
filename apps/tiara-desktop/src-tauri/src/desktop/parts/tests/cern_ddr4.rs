use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Micron 4/8/16 Gb DDR4 ball assignments, top view. Each row skips
// columns 4–6. Leading slash denotes a native inversion mark.
const BYTE: &str = "VDD VSSQ TDQS_c ~{DM}/~{DBI}/TDQS_t VSSQ VSS
 VPP VDDQ DQS_c DQ1 VDDQ ZQ
 VDDQ DQ0 DQS_t VDD VSS VDDQ
 VSSQ DQ4 DQ2 DQ3 DQ5 VSSQ
 VSS VDDQ DQ6 DQ7 VDDQ VSS
 VDD NC ODT CK_t CK_c VDD
 VSS NC CKE /CS NC TEN
 VDD A14/~{WE} /ACT A15/~{CAS} /RAS VSS
 VREFCA BG0 A10/AP A12/~{BC} BG1 VDD
 VSS BA0 A4 A3 BA1 VSS
 /RESET A6 A0 A1 A5 /ALERT
 VDD A8 A2 A9 A7 VPP
 VSS A11 PAR NF/NC A13 VDD";
const WORD: &str = "VDDQ VSSQ DQ8 UDQS_c VSSQ VDDQ
 VPP VSS VDD UDQS_t DQ9 VDD
 VDDQ DQ12 DQ10 DQ11 DQ13 VSSQ
 VDD VSSQ DQ14 DQ15 VSSQ VDDQ
 VSS ~{UDM}/~{UDBI} VSSQ ~{LDM}/~{LDBI} VSSQ VSS
 VSSQ VDDQ LDQS_c DQ1 VDDQ ZQ
 VDDQ DQ0 LDQS_t VDD VSS VDDQ
 VSSQ DQ4 DQ2 DQ3 DQ5 VSSQ
 VDD VDDQ DQ6 DQ7 VDDQ VDD
 VSS CKE ODT CK_t CK_c VSS
 VDD A14/~{WE} /ACT /CS /RAS VDD
 VREFCA BG0 A10/AP A12/~{BC} A15/~{CAS} VSS
 VSS BA0 A4 A3 BA1 TEN
 /RESET A6 A0 A1 A5 /ALERT
 VDD A8 A2 A9 A7 VPP
 VSS A11 PAR NF/NC A13 VDD";

fn verify_package(body: &Drawing, order: &str, device: &str) -> Result<(), String> {
    let signals = order.split_whitespace();
    assert_eq!(body.pins.len(), signals.clone().count());
    for (i, base) in signals.enumerate() {
        let row = "ABCDEFGHJKLMNPRT".chars().nth(i / 6).ok_or("row")?;
        let col = [1, 2, 3, 7, 8, 9][i % 6];
        let pad = format!("{row}{col}");
        let token = match (device, pad.as_str()) {
            ("MT40A2G8NRE", "A9") => "VSSQ",
            ("MT40A2G8NRE", "G2") => "CKE1",
            ("MT40A2G8NRE", "G8") => "/CS1",
            ("MT40A2G8NRE", "F2") => "ODT1",
            ("MT40A2G8NRE", "N7") => "NC",
            ("MT40A1G16RC" | "MT40A1G16TB", "L8") => "A16/~{RAS}",
            ("MT40A256M16GE", "M8") | ("MT40A512M8RH", "H7") => "/CAS",
            _ => base,
        };
        let name = token.trim_start_matches('/');
        let role = match name {
            "VDD" | "VSS" | "VDDQ" | "VSSQ" | "VREFCA" | "VPP" => "power_in",
            "ALERT" => "open_collector",
            "TDQS_c" => "output",
            "ZQ" => "passive",
            "NC" | "NF/NC" => "no_connect",
            s if s.contains("DQ") || s.contains("DBI") => "bidirectional",
            _ => "input",
        };
        let shape = match name {
            "CK_t" | "CK_c" => "clock",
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

type Device = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    bool,
);
const DEVICES: [Device; 13] = [
    (
        "MT40A1G16RC",
        WORD,
        "1G × 16",
        "3200 CL22",
        "Industrial",
        true,
    ),
    (
        "MT40A1G16TB",
        WORD,
        "1G × 16",
        "3200 CL22",
        "Commercial",
        false,
    ),
    (
        "MT40A1G8PM",
        BYTE,
        "1G × 8",
        "2400 CL16",
        "Commercial",
        false,
    ),
    (
        "MT40A1G8SA",
        BYTE,
        "1G × 8",
        "3200 CL22",
        "Commercial",
        true,
    ),
    (
        "MT40A1G8WE",
        BYTE,
        "1G × 8",
        "2400 CL16",
        "Automotive AAT",
        false,
    ),
    (
        "MT40A256M16GE",
        WORD,
        "256M × 16",
        "2400 CL16",
        "Commercial",
        false,
    ),
    (
        "MT40A2G8NRE",
        BYTE,
        "2 × 1G × 8",
        "2400 CL16",
        "TwinDie",
        true,
    ),
    (
        "MT40A512M16HA",
        WORD,
        "512M × 16",
        "2400 CL16",
        "Commercial or industrial",
        false,
    ),
    (
        "MT40A512M16JY",
        WORD,
        "512M × 16",
        "2400 CL16",
        "Automotive AIT",
        true,
    ),
    (
        "MT40A512M16LY",
        WORD,
        "512M × 16",
        "2666 CL19",
        "Commercial",
        true,
    ),
    (
        "MT40A512M16TB",
        WORD,
        "512M × 16",
        "3200 CL22",
        "Commercial",
        false,
    ),
    (
        "MT40A512M16TD",
        WORD,
        "512M × 16",
        "3200 CL22",
        "Automotive AIT",
        false,
    ),
    (
        "MT40A512M8RH",
        BYTE,
        "512M × 8",
        "2400 CL16",
        "Industrial",
        true,
    ),
];

#[test]
fn cern_ddr4_preserves_density_rank_and_supply_pins() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ddr4.tsm");
    for (name, order, org, speed, grade, obsolete) in DEVICES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        assert_eq!(desc.starts_with("Obsolete,"), obsolete);
        for detail in [speed, grade, "VPP 2.5 V"] {
            assert!(desc.contains(detail), "{name} {detail}");
        }
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "CFA1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order, name)?;
            if let Some(expected) = &original {
                assert_eq!(&wires, expected, "{name}");
                let present = labels(&body);
                for mark in [org, "DDR4 SDRAM", "BANK", "GROUP"] {
                    assert!(present.contains(&mark), "{name} {mark}");
                }
            } else {
                original = Some(wires);
            }
        }
    }
    Ok(())
}
