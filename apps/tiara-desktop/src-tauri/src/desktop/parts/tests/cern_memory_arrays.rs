use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Top-view ball maps. Slash marks an active-low command.
// MOBILE checks the MSA comparison drawing. The MA order is unconfirmed.
const MOBILE: &str = "DQ26 DQ24 VSS VDD DQ23 DQ21
DQ28 VDDQ VSSQ VDDQ VSSQ DQ19
VSSQ DQ27 DQ25 DQ22 DQ20 VDDQ
VSSQ DQ29 DQ30 DQ17 DQ18 VDDQ
VDDQ DQ31 NC NC DQ16 VSSQ
VSS DQM3 A3 A2 DQM2 VDD
A4 A5 A6 A10 A0 A1
A7 A8 A12 NC BA1 A11
CLK CKE A9 BA0 /CS /RAS
DQM1 NC NC /CAS /WE DQM0
VDDQ DQ8 VSS VDD DQ7 VSSQ
VSSQ DQ10 DQ9 DQ6 DQ5 VDDQ
VSSQ DQ12 DQ14 DQ1 DQ3 VDDQ
DQ11 VDDQ VSSQ VDDQ VSSQ DQ4
DQ13 DQ15 VSS VDD DQ0 DQ2";
const DDR4: &str = "VDDQ VSSQ DQ8 UDQS_c VSSQ VDDQ
VPP VSS VDD UDQS_t DQ9 VDD
VDDQ DQ12 DQ10 DQ11 DQ13 VSSQ
VDD VSSQ DQ14 DQ15 VSSQ VDDQ
VSS NF/~{UDM}/~{UDBI} VSSQ NF/~{LDM}/~{LDBI} VSSQ VSS
VSSQ VDDQ LDQS_c DQ1 VDDQ ZQ
VDDQ DQ0 LDQS_t VDD VSS VDDQ
VSSQ DQ4 DQ2 DQ3 DQ5 VSSQ
VDD VDDQ DQ6 DQ7 VDDQ VDD
VSS CKE ODT CK_t CK_c VSS
VDD A14/~{WE} /ACT /CS A16/~{RAS} VDD
VREFCA BG0 A10/AP A12/~{BC} A15/~{CAS} VSS
VSS BA0 A4 A3 BA1 TEN
/RESET A6 A0 A1 A5 /ALERT
VDD A8 A2 A9 A7 VPP
VSS A11 PAR NF/NC A13 VDD";
const DDR3: &str = "VSS VDD NC NC VSS VDD
VSS VSSQ DQ0 DM VSSQ VDDQ
VDDQ DQ2 DQS DQ1 DQ3 VSSQ
VSSQ NC ~{DQS} VDD VSS VSSQ
VREFDQ VDDQ NC NC NC VDDQ
NC VSS /RAS CK VSS NC
ODT VDD /CAS ~{CK} VDD CKE
NC /CS /WE A10/AP ZQ NC
VSS BA0 BA2 NC VREFCA VSS
VDD A3 A0 A12/~{BC} BA1 VDD
VSS A5 A2 A1 A4 VSS
VDD A7 A9 A11 A6 VDD
VSS /RESET A13 A14 A8 VSS";
const HYPER: &str = "- RFU /CS /RESET RFU
~{CK} CK VSS VCC RFU
VSSQ RFU RWDS DQ2 RFU
VCCQ DQ1 DQ0 DQ3 DQ4
DQ7 DQ6 DQ5 VCCQ VSSQ";

fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    let columns: &[u8] = if order == HYPER {
        &[1, 2, 3, 4, 5]
    } else {
        &[1, 2, 3, 7, 8, 9]
    };
    let signals = order.split_whitespace();
    assert_eq!(
        body.pins.len(),
        signals.clone().filter(|s| *s != "-").count()
    );
    for (i, token) in signals.enumerate() {
        if token == "-" {
            continue;
        }
        let row = "ABCDEFGHJKLMNPRT"
            .chars()
            .nth(i / columns.len())
            .ok_or("row")?;
        let col = columns[i % columns.len()];
        let pad = format!("{row}{col}");
        let name = token.trim_start_matches('/');
        let role = match name {
            "VDD" | "VSS" | "VDDQ" | "VSSQ" | "VREFDQ" | "VREFCA" | "VPP" | "VCC" | "VCCQ" => {
                "power_in"
            }
            "NC" | "RFU" | "NF/NC" => "no_connect",
            "ALERT" => "open_collector",
            "ZQ" => "passive",
            "RWDS" | "NF/~{UDM}/~{UDBI}" | "NF/~{LDM}/~{LDBI}" => "bidirectional",
            s if s.contains("DQ") && !s.starts_with("DQM") => "bidirectional",
            _ => "input",
        };
        let shape = match name {
            "CLK" | "CK" | "~{CK}" | "CK_t" | "CK_c" => "clock",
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
);
const DEVICES: [Device; 5] = [
    (
        "AS4C16M32MA",
        MOBILE,
        "16M × 32",
        "Mobile SDRAM",
        "512 Mbit",
    ),
    ("AS4C512M16D4B", DDR4, "512M × 16", "DDR4 SDRAM", "8 Gbit"),
    ("K4B2G0446B", DDR3, "512M × 4", "DDR3 SDRAM", "2 Gbit"),
    ("S27KS0642GABHV02", HYPER, "8M × 8", "HyperRAM", "64 Mbit"),
    (
        "S27KS0642GABHV02 [alt]",
        HYPER,
        "8M × 8",
        "HyperRAM",
        "64 Mbit",
    ),
];

#[test]
fn cern_memory_arrays_match_top_views_in_both_styles() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("memory.tsm");
    for (name, order, org, header, density) in DEVICES {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        assert_eq!(desc.contains("order code unconfirmed"), order == MOBILE);
        assert!(desc.contains(density), "{name}");
        assert!(!desc.contains("Flash"));
        let mut original = None;
        for (style, reference) in [(1, "IC1"), (2, "CFA1")] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            assert_eq!(state.parts[0].label, reference);
            let (wires, body) = probe_groups(item, 1, style, &[], &saved, &[])?;
            verify_package(&body, order)?;
            if let Some(expected) = &original {
                assert_eq!(&wires, expected, "{name}");
                let present = labels(&body);
                assert_eq!(present.contains(&"BANK"), order != HYPER);
                if order == DDR4 {
                    assert!(present.contains(&"15") && !present.contains(&"16"));
                }
                for mark in [org, header, "D"] {
                    assert!(present.contains(&mark), "{name} {mark}");
                }
            } else {
                original = Some(wires);
            }
        }
    }
    Ok(())
}
