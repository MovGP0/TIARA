use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending package order. A slash denotes an active-low control.
// The CERN C04-129 footprint numbers its optional central land 9.
const SPI: &str = "/CS SO /WP VSS SI SCK /HOLD VCC";
const MICRO: &str = "CS CLK DI DO VSS NC NC VCC";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VDD" | "VSS" | "VBAT" => "power_in",
            "DO" | "SO" => "tri_state",
            "NC" => "no_connect",
            "EP" => "passive",
            "SIO0" | "SIO1" | "SIO2" | "SIO3" => "bidirectional",
            _ => "input",
        };
        let pad = (i + 1).to_string();
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost serial memory lead")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if matches!(sig, "SCK" | "CLK") {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{sig} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    assert_eq!(body.pins.len(), order.split_ascii_whitespace().count());
    Ok(())
}

#[test]
fn cern_serial_memory_preserves_package_order_polarity_and_width() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("serial-memory.tsm");
    for (name, order, depth, protocol) in [
        (
            "23LCV04M-I/SL",
            "/CS SO SIO2 VSS NC NC NC NC NC VBAT SI SCK /HOLD VCC",
            "512k×8",
            "SPI/SDI/SQI",
        ),
        (
            "23LCV1024-I/SN",
            "/CS SO NC VSS SI SCK VBAT VCC",
            "128k×8",
            "SPI/SDI",
        ),
        ("25AA02E48-I/SN", SPI, "256×8", "SPI"),
        ("25AA02E48T-I/OT", "SCK VSS SI SO /CS VDD", "256×8", "SPI"),
        ("25AA02E64-I/SN", SPI, "256×8", "SPI"),
        (
            "25AA160DT-I/MNY",
            "/CS SO /WP VSS SI SCK /HOLD VCC EP",
            "2k×8",
            "SPI",
        ),
        ("93C46B-SN", MICRO, "64×16", "MICROWIRE"),
        (
            "93LC56B-I/OT",
            "DO VSS DI CLK CS VCC",
            "128×16",
            "MICROWIRE",
        ),
        (
            "93LC56BT-E/MN",
            "CS CLK DI DO VSS NC NC VCC EP",
            "128×16",
            "MICROWIRE",
        ),
        (
            "93LC56C-SN",
            "CS CLK DI DO VSS ORG NC VCC",
            "256×8 / 128×16",
            "MICROWIRE",
        ),
        ("93LC66B-I/P", MICRO, "256×16", "MICROWIRE"),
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
        let kind = if name.starts_with("23") {
            "SRAM"
        } else {
            "EEPROM"
        };
        for m in [kind, protocol, depth] {
            assert!(texts.contains(&m), "{name} {m}");
        }
        assert_eq!(texts.contains(&"EUI-48"), name.contains("E48"), "{name}");
        assert_eq!(texts.contains(&"EUI-64"), name.contains("E64"), "{name}");
        assert_eq!(
            texts.contains(&"ORG 1 ×16"),
            order.contains("ORG"),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn cern_serial_memory_sio_choices_round_trip_in_both_styles() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("sio.tsm");
    for (name, pads, order) in [
        ("23LCV1024-I/SN", "5 2", "/CS SIO1 NC VSS SIO0 SCK VBAT VCC"),
        (
            "23LCV04M-I/SL",
            "11 2",
            "/CS SIO1 SIO2 VSS NC NC NC NC NC VBAT SIO0 SCK /HOLD VCC",
        ),
        (
            "23LCV04M-I/SL",
            "11 2 13",
            "/CS SIO1 SIO2 VSS NC NC NC NC NC VBAT SIO0 SCK SIO3 VCC",
        ),
    ] {
        let item = find(&items, name)?;
        let choices: Vec<_> = pads
            .split_ascii_whitespace()
            .map(|pad| (pad.to_owned(), 1))
            .collect();
        for style in [1, 2] {
            let (_, body) = probe_groups(item, 1, style, &choices, &saved, &[])?;
            contacts(&body, order)?;
        }
    }
    Ok(())
}
