use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Package order from ST figure 2, Renesas page 2 and Microchip DS20005008D
// figure 2. Slash denotes an active-low terminal, including write controls.
const EPROM: &str = "VPP /E Q15 Q14 Q13 Q12 Q11 Q10 Q9 Q8
    VSS Q7 Q6 Q5 Q4 Q3 Q2 Q1 Q0 /G
    A0 A1 A2 A3 A4 A5 A6 A7 A8 VSS
    A9 A10 A11 A12 A13 A14 A15 A16 A17 VCC";
const EEPROM: &str = "A0 A1 A2 VSS SDA SCL WP VCC";
const SST: &str = "A15 A14 A13 A12 A11 A10 A9 A8 A19 A20 /WE /RST
    A21 /WP NC A18 A17 A7 A6 A5 A4 A3 A2 A1
    A0 /CE VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11
    VDD DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15 VSS NC A16";

// Micron P30 figure 9, top view. Only 512 Mbit uses A25 on B6.
// A1 is the low bit of the 16-bit word address.
const P30: &str = "A1 A6 A8 VPP A13 VCC A18 A22
    A2 VSS A9 /CE A14 NC A19 RFU
    A3 A7 A10 A12 A15 /WP A20 A21
    A4 A5 A11 /RST VCCQ VCCQ A16 A17
    DQ8 DQ1 DQ9 DQ3 DQ4 CLK DQ15 RFU
    RFU DQ0 DQ10 DQ11 DQ12 /ADV WAIT /OE
    A23 RFU DQ2 VCCQ DQ5 DQ6 DQ14 /WE
    RFU VSS VCC VSS DQ13 VSS DQ7 A24";

fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    let signals = order.split_whitespace();
    assert_eq!(body.pins.len(), signals.clone().count());
    for (i, token) in signals.enumerate() {
        let pad = if order == P30 {
            let row = "ABCDEFGH".chars().nth(i / 8).ok_or("invalid P30 row")?;
            format!("{row}{}", i % 8 + 1)
        } else {
            (i + 1).to_string()
        };
        let name = token.trim_start_matches('/');
        let role = match name {
            "VCC" | "VPP" | "VSS" | "VDD" | "VCCQ" => "power_in",
            "WAIT" => "tri_state",
            "NC" if order == P30 => "free",
            "NC" | "RFU" => "no_connect",
            // EPROM Q outputs accept data during programming (ST table 2).
            s if s == "SDA" || s.starts_with('Q') || s.starts_with("DQ") => "bidirectional",
            _ => "input",
        };
        let shape = match name {
            "CLK" | "SCL" => "clock",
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

#[test]
fn cern_programmable_memory_preserves_programming_and_read_controls() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("programmable-memory.tsm");
    for (name, order, details, marks) in [
        (
            "M27C4002-12F1",
            EPROM,
            ["4 Mbit", "120 ns", "FDIP40W"],
            ["UV EPROM", "256k × 16", "OUT EN", "PROG"],
        ),
        (
            "R1EX24002A",
            EEPROM,
            ["2 Kbit", "1.8 to 5.5 V", "400 kHz"],
            ["EEPROM", "256 × 8", "I²C", "PROTECT"],
        ),
        (
            "SST39VF6401B-70-4C-EKE",
            SST,
            ["64 Mbit", "bottom boot", "TSOP48"],
            ["NOR FLASH", "4M × 16", "WRITE", "READ"],
        ),
        (
            "PC28F256P30BFA",
            P30,
            ["256 Mbit", "bottom parameter", "52 MHz"],
            ["NOR FLASH", "16M × 16", "LATCH", "SYNC"],
        ),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        assert_eq!(desc.starts_with("Obsolete,"), matches!(order, EEPROM | P30));
        for detail in details {
            assert!(desc.contains(detail), "{name} {detail}");
        }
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
                for mark in marks {
                    assert!(present.contains(&mark), "{name} {mark}");
                }
            } else {
                original = Some(wires);
            }
        }
    }
    Ok(())
}
