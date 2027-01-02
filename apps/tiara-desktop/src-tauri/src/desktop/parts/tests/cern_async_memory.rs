use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Pin order from the supplier top views. BSI p. 1, CAT22C10 Rev R p. 1,
// ISSI Rev B p. 3 (A1 through H6) and Samsung Rev 4 p. 4. A slash means active low.
const BSI: &str = "A4 A3 A2 A1 A0 /CE1 NC NC DQ0 DQ1 VCC VSS DQ2 DQ3 NC A20 /WE A19 A18 A17 A16 A15 \
    A14 A13 A12 A11 A10 A9 NC NC DQ4 DQ5 VCC VSS DQ6 DQ7 NC NC A8 CE2 /OE A7 A6 A5";
const NV: &str = "A4 A3 A2 A1 A0 /CS VSS /STORE /RECALL /WE IO1 IO2 IO3 IO4 A5 VCC";
const BGA: &str = "/LB /OE A0 A1 A2 /ZZ DQ8 /UB A3 A4 /CE DQ0 DQ9 DQ10 A5 A6 DQ1 DQ2 VSSQ DQ11 A17 A7 DQ3 VDD \
    VDDQ DQ12 A21 A16 DQ4 VSS DQ14 DQ13 A14 A15 DQ5 DQ6 DQ15 A19 A12 A13 /WE DQ7 A18 A8 A9 A10 A11 A20";
const SAMSUNG: &str = "A0 A1 A2 A3 A4 /CS IO1 IO2 IO3 IO4 VCC VSS IO5 IO6 IO7 IO8 /WE A5 A6 A7 A8 A9 \
    A10 A11 A12 A13 A14 NC IO9 IO10 IO11 IO12 VCC VSS IO13 IO14 IO15 IO16 /LB /UB /OE A15 A16 A17";

fn verify_package(body: &Drawing, order: &str) -> Result<(), String> {
    let signals = order.split_ascii_whitespace().collect::<Vec<_>>();
    assert_eq!(body.pins.len(), signals.len());
    for (i, entry) in signals.iter().enumerate() {
        let pad = if order == BGA {
            format!("{}{}", char::from(b"ABCDEFGH"[i / 6]), i % 6 + 1)
        } else {
            (i + 1).to_string()
        };
        let name = entry.trim_start_matches('/');
        let role = match name {
            "VDD" | "VSS" | "VDDQ" | "VSSQ" | "VCC" => "power_in",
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
fn cern_async_memory_preserves_transfer_controls_and_byte_lanes() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("async-memory.tsm");
    for (name, mpn, order, supply, function) in [
        (
            "BS62LV1600EIP55",
            "BS62LV1600EIP55",
            BSI,
            "55 ns at 3.0 to 5.5 V",
            "RAM 2M × 8",
        ),
        (
            "CAT22C10W",
            "CAT22C10WI-30-T1",
            NV,
            "300 ns, 5 V",
            "NVRAM 64 × 4",
        ),
        (
            "IS66WVE4M16BLL",
            "IS66WVE4M16BLL-70BLI",
            BGA,
            "2.7 to 3.6 V",
            "PSRAM 4M × 16",
        ),
        (
            "K6R4016V1D-K",
            "K6R4016V1D-KI10",
            SAMSUNG,
            "44-pin SOJ, industrial",
            "RAM 256k × 16",
        ),
        (
            "K6R4016V1D-T",
            "K6R4016V1D-TC10",
            SAMSUNG,
            "TSOP II, commercial",
            "RAM 256k × 16",
        ),
        (
            "K6R4016V1D-U",
            "K6R4016V1D-UI10",
            SAMSUNG,
            "TSOP II, industrial, lead-free",
            "RAM 256k × 16",
        ),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let description = symbol.field("Description");
        assert!(description.contains(mpn), "{name}");
        assert!(description.contains(supply), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        verify_package(&standard, order)?;
        verify_package(&iec, order)?;
        let marks = labels(&iec);
        let qualifiers: &[&str] = match order {
            BSI => &["2M−1", "G4", "3,4C1/G2", "~{2},3,4EN"],
            NV => &[
                "63",
                "RAM → NV",
                "NV → RAM",
                "G4",
                "G5",
                "3,~{4},~{5}C1/G2",
                "~{2},3,~{4},~{5}EN",
            ],
            BGA => &[
                "4M−1",
                "G6",
                "DPD / PAR / CR",
                "3,~{6}C1/G2",
                "~{2},3,~{6}EN",
                "DQ8–15",
                "DQ0–7",
            ],
            _ => &["256k−1", "3C1/G2", "~{2},3EN", "IO9–16", "IO1–8"],
        };
        for mark in [function, "G3", "A,1D"].iter().chain(qualifiers) {
            assert!(marks.contains(mark), "{name} {mark}");
        }
    }
    Ok(())
}
