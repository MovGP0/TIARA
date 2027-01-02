use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// EMxxLXB v1.6 tables 1–2 and EMxxLX v3.2 table 2. BGA starts at A2.
// Other maps follow ISSI A8 p. 3, MR10Q010 fig. 3 and MR2xH40 fig. 3.
// "/" means active low. Pad 9 is the CERN footprint's exposed land.
const BALLS: &str = "A2 A3 A4 A5 B1 B2 B3 B4 B5 C1 C2 C3 C4 C5 D1 D2 D3 D4 D5 E1 E2 E3 E4 E5";
const BGA: &str =
    "NC RFU /RESET /INT RFU CK VSS VDD RFU VSS /CS DS /WP RFU VDD SO SI IO3 NC NC NC NC VDD VSS";
const DFN: &str = "/CS SO /WP VSS SI CK /RESET VDD EP";
const ISSI: &str = "/CS SO DNU VSS SI SCK /HOLD VDD";
const QUAD: &str = "/HOLD VDDQ VDD NC NC VDD /CS SO /WP VSSQ VSS NC NC VSS SI SCK";
const SPI: &str = "/CS SO /WP VSS SI SCK /HOLD VDD EP";

fn verify_ram_contacts(body: &Drawing, pads: &[String], expected: &[&str]) -> Result<(), String> {
    assert_eq!(body.pins.len(), expected.len());
    assert_eq!(pads.len(), expected.len());
    for (number, signal) in pads.iter().zip(expected) {
        let name = signal.trim_start_matches('/');
        let role = match name {
            "VDD" | "VDDQ" | "VSS" | "VSSQ" => "power_in",
            "INT" => "open_collector",
            "DS" | "SO" => "tri_state",
            "NC" | "RFU" | "DNU" => "no_connect",
            "EP" => "passive",
            "IO0" | "IO1" | "IO2" | "IO3" | "SIO0" | "SIO1" | "SIO2" | "SIO3" => "bidirectional",
            _ => "input",
        };
        let shape = if signal.starts_with('/') {
            "inverted"
        } else if matches!(name, "CK" | "SCK") {
            "clock"
        } else {
            "line"
        };
        check(body, number, name, role)?;
        let pin = body.terminal(number).ok_or("lost serial memory pin")?;
        assert_eq!(pin.shape, shape, "{name} {number}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    Ok(())
}

#[test]
fn cern_serial_ram_preserves_selectable_bus_pins_and_exposed_lands() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("serial-ram.tsm");
    let bus_widths = &[0, 2, 4][..];
    for (name, order, size, mode, widths) in [
        ("EM004LXQBB", BGA, "512k", "xSPI ×1/×2/×4", bus_widths),
        ("EM004LXQBDH", DFN, "512k", "xSPI ×1/×2/×4", bus_widths),
        ("EM008LXQADG", DFN, "1M", "xSPI ×1/×2/×4", bus_widths),
        (
            "IS62WVS5128FxLL-xxNL",
            ISSI,
            "2×256k",
            "SPI / SDI / SQI",
            bus_widths,
        ),
        ("MR10Q010", QUAD, "128k", "SPI / QPI", &[0, 4]),
        ("MR25H40", SPI, "512k", "SPI", &[0]),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let pads: Vec<_> = if order == BGA {
            BALLS.split_ascii_whitespace().map(str::to_owned).collect()
        } else {
            (1..=order.split_ascii_whitespace().count())
                .map(|n| n.to_string())
                .collect()
        };
        // One-based offsets into the maps above. D4 is always IO3 on the BGA.
        let positions = match order {
            BGA => &[17, 16, 13][..],
            QUAD => &[15, 8, 9, 1],
            _ => &[5, 2, 3, 7],
        };
        let lanes = if order == ISSI {
            ["SIO0", "SIO1", "SIO2", "SIO3"]
        } else {
            ["IO0", "IO1", "IO2", "IO3"]
        };
        for &width in widths {
            let mut selected = Vec::new();
            let mut expected: Vec<_> = order.split_ascii_whitespace().collect();
            for (&pos, lane) in positions.iter().zip(lanes).take(width) {
                expected[pos - 1] = lane;
                selected.push((pads[pos - 1].clone(), 1));
            }
            let (wires, standard) = probe_groups(item, 1, 1, &selected, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, &selected, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            verify_ram_contacts(&standard, &pads, &expected)?;
            verify_ram_contacts(&iec, &pads, &expected)?;
            let texts = labels(&iec);
            let density = format!("RAM {size} × 8");
            for mark in [
                mode,
                density.as_str(),
                if order == ISSI { "[SRAM]" } else { "[MRAM]" },
            ] {
                assert!(texts.contains(&mark), "{name} {mark}");
            }
        }
    }
    Ok(())
}
