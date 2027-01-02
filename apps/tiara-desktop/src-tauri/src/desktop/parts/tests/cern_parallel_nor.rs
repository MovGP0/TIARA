use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, placement};
use tiara_circuit::schematic_document::Point;
use tiara_parts::drawing::Drawing;

// Slash at the start marks native inversion. On the shared WP/ACC and
// RY/BY pins, only the overlined function is active low.
// Cypress 002-00886 figure 4.3 and Infineon 001-98285 figures 36 and 34.
const GL_P: &str = "NC A22 A15 A14 A13 A12 A11 A10 A9 A8 A19 A20 /WE /RESET
    A21 ~{WP}/ACC RY/~{BY} A18 A17 A7 A6 A5 A4 A3 A2 A1 NC NC
    VIO NC A0 /CE VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11
    VCC DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15/A-1 VSS /BYTE A16 NC NC";
const GL_BGA: &str = "NC A3 A7 RY/~{BY} /WE A9 A13 NC
    NC A4 A17 /WP /RESET A8 A12 A22
    NC A2 A6 A18 A21 A10 A14 A23
    NC A1 A5 A20 A19 A11 A15 VIO
    DNU A0 DQ0 DQ2 DQ5 DQ7 A16 VSS
    VIO /CE DQ8 DQ10 DQ12 DQ14 RFU NC
    RFU /OE DQ9 DQ11 VCC DQ13 DQ15 NC
    NC VSS DQ1 DQ3 DQ4 DQ6 VSS NC";
const GL_TSOP: &str = "A23 A22 A15 A14 A13 A12 A11 A10 A9 A8 A19 A20 /WE /RESET
    A21 /WP RY/~{BY} A18 A17 A7 A6 A5 A4 A3 A2 A1 RFU DNU
    VIO RFU A0 /CE VSS /OE DQ0 DQ8 DQ1 DQ9 DQ2 DQ10 DQ3 DQ11
    VCC DQ4 DQ12 DQ5 DQ13 DQ6 DQ14 DQ7 DQ15 VSS RFU A16 NC NC";

// Cypress 002-01747 figure 4.1. Only the four corners are populated
// in rows A and M. The last ball on row H is H9, despite a repeated H2.
const WS: &str = "NC NC
    /AVD VSS CLK RFU VCC RFU RFU RFU
    /WP A7 RFU ACC /WE A8 A11 RFU
    A3 A6 RFU /RESET RFU A19 A12 A15
    A2 A5 A18 RDY A20 A9 A13 A21
    A1 A4 A17 RFU A23 A10 A14 A22
    A0 VSS DQ1 RFU RFU DQ6 RFU A16
    /F-CE /OE DQ9 DQ3 DQ4 DQ13 DQ15 RFU
    RFU DQ0 DQ10 VCC RFU DQ12 DQ7 VSS
    RFU DQ8 DQ2 DQ11 RFU DQ5 DQ14 RFU
    RFU RFU VSS VCC RFU RFU VCCQ RFU
    NC NC";

fn package_pin(order: &str, index: usize) -> Result<String, String> {
    let (row, column) = match order {
        GL_BGA => (index / 8, index % 8 + 1),
        WS => match index {
            0 | 1 => (0, 1 + index * 9),
            82 | 83 => (11, 1 + (index - 82) * 9),
            _ => (1 + (index - 2) / 8, 2 + (index - 2) % 8),
        },
        _ => return Ok((index + 1).to_string()),
    };
    let letter = "ABCDEFGHJKLM".chars().nth(row).ok_or("invalid BGA row")?;
    Ok(format!("{letter}{column}"))
}

fn verify_package(body: &Drawing, order: &str, device: &str) -> Result<(), String> {
    let signals = order.split_whitespace();
    assert_eq!(body.pins.len(), signals.clone().count());
    for (i, token) in signals.enumerate() {
        let pad = package_pin(order, i)?;
        let name = if device == "S29WS512P" && pad == "G8" {
            "A24"
        } else {
            token.trim_start_matches('/')
        };
        let role = match name {
            "VCC" | "VSS" | "VIO" | "VCCQ" => "power_in",
            "RY/~{BY}" => "open_collector",
            "RDY" => "tri_state",
            "NC" if matches!(order, GL_TSOP | GL_BGA) => "free",
            "NC" | "RFU" | "DNU" => "no_connect",
            s if s.starts_with("DQ") => "bidirectional",
            _ => "input",
        };
        let shape = match name {
            "CLK" => "clock",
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
fn cern_parallel_nor_preserves_bus_modes_and_ready_outputs() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("parallel-nor.tsm");
    for (name, order, details, marks) in [
        (
            "S29GL128P10TFI010",
            GL_P,
            ["128 Mbit", "16M x 8", "TSOP56"],
            ["NOR FLASH", "8M × 16 / 16M × 8", "× 8", "PROTECT"],
        ),
        (
            "S29GL256S10DHIV10",
            GL_BGA,
            ["VCC 2.7 to 3.6 V", "VIO 1.65 V to VCC", "FBGA64"],
            ["NOR FLASH", "16M × 16", "READ", "WRITE"],
        ),
        (
            "S29GL256S10TFI020",
            GL_TSOP,
            ["lowest sector", "100 ns", "TSOP56"],
            ["NOR FLASH", "16M × 16", "READ", "WRITE"],
        ),
        (
            "S29WS256P",
            WS,
            ["256 Mbit", "80 MHz", "FBGA84"],
            ["BURST NOR", "16M × 16", "LATCH", "SYNC"],
        ),
        (
            "S29WS512P",
            WS,
            ["512 Mbit", "80 MHz", "FBGA84"],
            ["BURST NOR", "32M × 16", "LATCH", "SYNC"],
        ),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let desc = symbol.field("Description");
        assert_eq!(desc.starts_with("Obsolete,"), order == GL_P);
        for detail in details {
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
