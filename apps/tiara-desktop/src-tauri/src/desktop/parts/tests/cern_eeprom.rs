use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending package order from Microchip and onsemi pin tables. For the DFN,
// pad 9 is the optional exposed pad in CERN's footprint.
const EIGHT: &str = "A0 A1 A2 VSS SDA SCL WP VCC";
const DFN: &str = "A0 A1 A2 VSS SDA SCL WP VCC EP";
const AT_EIGHT: &str = "A0 A1 A2 GND SDA SCL WP VCC";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (i, sig) in order.split_ascii_whitespace().enumerate() {
        let role = match sig {
            "VCC" | "VSS" | "GND" => "power_in",
            "SDA" => "bidirectional",
            // The 24FC02 permits strapping unused leads to either rail.
            "NC" if !order.starts_with("NC NC NC ") => "no_connect",
            "EP" | "NC" => "passive",
            _ => "input",
        };
        let pad = (i + 1).to_string();
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost EEPROM lead")?;
        assert_eq!(
            pin.shape,
            if sig == "SCL" { "clock" } else { "line" },
            "{sig} {pad}"
        );
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    Ok(())
}

#[test]
fn cern_eeprom_keeps_serial_pins_protection_and_address_straps() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("eeprom.tsm");
    for (name, order, depth) in [
        ("24AA014T-I/MS", EIGHT, "128×8"),
        ("24AA025E48-I/SN", "A0 A1 A2 VSS SDA SCL NC VCC", "256×8"),
        ("24AA025E48T-I/OT", "SCL VSS SDA A1 A0 VCC", "256×8"),
        ("24AA02E48T-I/OT", "SCL VSS SDA VCC NC", "256×8"),
        ("24AA16T-X/OT", "SCL VSS SDA VCC WP", "2k×8"),
        ("24AA256-I/SN", EIGHT, "32k×8"),
        ("24AA32AT-I/MC", DFN, "4k×8"),
        ("24AA64T-I/MC", DFN, "8k×8"),
        ("24AA64T-I/MS", EIGHT, "8k×8"),
        ("24FC02-I/ST", "NC NC NC VSS SDA SCL WP VCC", "256×8"),
        ("24FC512-I/SM", EIGHT, "64k×8"),
        ("24FC64-I/MC", DFN, "8k×8"),
        ("24LC024H-I/SN", EIGHT, "256×8"),
        ("24LC256-I/SN", EIGHT, "32k×8"),
        ("24LC64-I/MS", EIGHT, "8k×8"),
        ("AT24C01BN-SH", AT_EIGHT, "128×8"),
        ("AT24C16C-STUM", "SCL GND SDA VCC WP", "2k×8"),
        ("AT24C32E-XHM", AT_EIGHT, "4k×8"),
        ("AT24C64AN-10SU", AT_EIGHT, "8k×8"),
        ("AT24C64D-SSH", AT_EIGHT, "8k×8"),
        ("AT24CS32-MAHM", "A0 A1 A2 GND SDA SCL WP VCC EP", "4k×8"),
        ("AT24MAC402-XHM", AT_EIGHT, "256×8"),
        ("AT24MAC602-XHM", AT_EIGHT, "256×8"),
        ("CAT24C08YI-GT3", "NC NC A2 VSS SDA SCL WP VCC", "1k×8"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let (wires, standard) = probe_groups(item, 1, 1, &[], &saved, &[])?;
        let (connections, iec) = probe_groups(item, 1, 2, &[], &saved, &[])?;
        assert_eq!(wires, connections, "{name}");
        for body in [&standard, &iec] {
            contacts(body, order)?;
        }
        let texts = labels(&iec);
        assert_eq!(
            texts.contains(&"EUI-64"),
            name == "AT24MAC602-XHM",
            "{name}"
        );
        assert_eq!(
            texts.contains(&"SN 128"),
            matches!(name, "AT24CS32-MAHM" | "AT24MAC402-XHM" | "AT24MAC602-XHM"),
            "{name}"
        );
        if name == "AT24C16C-STUM" {
            assert!(symbol.field("Description").contains("2048"));
        }
        for m in ["EEPROM", "I²C", depth] {
            assert!(texts.contains(&m), "{name} {m}");
        }
        assert_eq!(
            texts.contains(&"CS"),
            order.contains("A0") || order.contains("A2"),
            "{name}"
        );
        assert_eq!(
            texts.contains(&"EUI-48"),
            name.contains("E48") || name == "AT24MAC402-XHM",
            "{name}"
        );
        assert_eq!(
            texts.contains(&"80h–FFh"),
            name == "24LC024H-I/SN",
            "{name}"
        );
    }
    Ok(())
}
