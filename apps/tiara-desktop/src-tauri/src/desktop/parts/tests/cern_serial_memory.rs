use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// Ascending package order. A leading slash denotes an active-low control.
// The CERN C04-129 footprint numbers its optional central land 9.
const SPI: &str = "/CS SO /WP VSS SI SCK /HOLD VCC";
const MICRO: &str = "CS CLK DI DO VSS NC NC VCC";

const ST_I2C: &str = "E0 E1 E2 VSS SDA SCL /WC VCC";
const ST_MICRO: &str = "S C D Q VSS ORG DU VCC";

const FLASH_SO8: &str = "/S Q /W VSS D C /HOLD VCC";
// The bar applies only to W. VPP shares its pad.
const FLASH_SO16: &str = "/HOLD VCC DU DU DU DU /S Q ~{W}/VPP VSS DU DU DU DU D C";
const DUAL: &str = "/S DQ1 ~{W}/VPP VSS DQ0 C /HOLD VCC";

const FRAM_SPI: &str = "/CS SO /WP VSS SI SCK /HOLD VDD";
const FRAM_DFN: &str = "/CS SO /WP VSS SI SCK /HOLD VDD NC";

fn contacts(body: &Drawing, order: &str) -> Result<(), String> {
    for (i, entry) in order.split_ascii_whitespace().enumerate() {
        let sig = entry.trim_start_matches('/');
        let role = match sig {
            "VCC" | "VDD" | "VSS" | "VBAT" => "power_in",
            "DO" | "SO" | "Q" => "tri_state",
            // Microwire DU can be strapped. Flash SO16 DU must stay open.
            "DU" if order == FLASH_SO16 => "no_connect",
            "NC" => "no_connect",
            "EP" | "DU" | "DNU" => "passive",
            "DQ0" | "DQ1" | "SDA" | "SIO0" | "SIO1" | "SIO2" | "SIO3" => "bidirectional",
            _ => "input",
        };
        let pad = (i + 1).to_string();
        check(body, &pad, sig, role)?;
        let pin = body.terminal(&pad).ok_or("lost serial memory lead")?;
        let shape = if entry.starts_with('/') {
            "inverted"
        } else if matches!(sig, "SCK" | "CLK" | "SCL" | "C") {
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

const DEVICES: [(&str, &str, &str, &str); 36] = [
    ("CY15B104Q", FRAM_DFN, "512k×8", "SPI"),
    (
        "CY15B104QN-50SX",
        "/CS SO /WP VSS SI SCK DNU VDD",
        "512k×8",
        "SPI",
    ),
    ("FM24CL04B-G", "NC A1 A2 VSS SDA SCL WP VDD", "512×8", "I²C"),
    ("FM24W256", "A0 A1 A2 VSS SDA SCL WP VDD", "32k×8", "I²C"),
    ("FM25L04B", FRAM_DFN, "512×8", "SPI"),
    ("FM25V01-G", FRAM_SPI, "16k×8", "SPI"),
    ("FM25V05-G", FRAM_SPI, "64k×8", "SPI"),
    (
        "FM25V20A",
        "/CS SO /WP VSS SI SCK DNU VDD NC",
        "256k×8",
        "SPI",
    ),
    ("FM25W256-G", FRAM_SPI, "32k×8", "SPI"),
    ("M25P05-A", FLASH_SO8, "64k×8", "SPI"),
    (
        "M25P128-VME",
        "/S Q ~{W}/VPP VSS D C /HOLD VCC EP",
        "16M×8",
        "SPI",
    ),
    ("M25P128-VMF", FLASH_SO16, "16M×8", "SPI"),
    ("M25P32-VMF", FLASH_SO16, "4M×8", "SPI"),
    ("M25P80-VMN6P", FLASH_SO8, "1M×8", "SPI"),
    ("M25PX80-VMN6P", DUAL, "1M×8", "SPI ×1/×2"),
    ("M25PX80-VMN6P [alt]", DUAL, "1M×8", "SPI ×1/×2"),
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
    ("M24128-DFMN6", ST_I2C, "16k×8", "I²C"),
    ("M24256-BRDW6P", ST_I2C, "32k×8", "I²C"),
    (
        "M24C02-RMC",
        "E0 E1 E2 VSS SDA SCL /WC VCC EP",
        "256×8",
        "I²C",
    ),
    ("M24C02‐RDW", ST_I2C, "256×8", "I²C"),
    (
        "M24M01E-FMC6TG",
        "NC NC NC VSS SDA SCL /WC VCC EP",
        "128k×8",
        "I²C",
    ),
    ("M93C46-MN", ST_MICRO, "128×8 / 64×16", "MICROWIRE"),
    ("M93C46-WMN6TP", ST_MICRO, "128×8 / 64×16", "MICROWIRE"),
    ("M93C66-WMN6TP", ST_MICRO, "512×8 / 256×16", "MICROWIRE"),
    ("M95080", "/S Q /W VSS D C /HOLD VCC", "1k×8", "SPI"),
];

#[test]
fn cern_serial_memory_preserves_package_order_polarity_and_width() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("serial-memory.tsm");
    for (name, order, depth, protocol) in DEVICES {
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
            // These instructions must be visible even on the standard drawing.
            let notes = labels(body);
            assert_eq!(notes.contains(&"Tie to VDD"), name == "FM25V20A", "{name}");
            assert_eq!(
                notes.contains(&"Open or VDD"),
                name == "CY15B104QN-50SX",
                "{name}"
            );
            assert_eq!(notes.contains(&"Float"), name == "CY15B104Q", "{name}");
            assert_eq!(
                notes.contains(&"No solder"),
                matches!(name, "FM25L04B" | "FM25V20A"),
                "{name}"
            );
        }
        let texts = labels(&iec);
        let kind = if name.starts_with("FM") || name.starts_with("CY15") {
            "F-RAM"
        } else if name.starts_with("M25") {
            "FLASH"
        } else if name.starts_with("23") {
            "SRAM"
        } else {
            "EEPROM"
        };
        for m in [kind, protocol, depth] {
            assert!(texts.contains(&m), "{name} {m}");
        }
        assert_eq!(texts.contains(&"OTP 64×8"), order == DUAL, "{name}");
        assert_eq!(texts.contains(&"ID 64×8"), name == "M24128-DFMN6", "{name}");
        assert_eq!(
            texts.contains(&"ID 256×8"),
            name == "M24M01E-FMC6TG",
            "{name}"
        );
        assert_eq!(texts.contains(&"CDA"), name == "M24M01E-FMC6TG", "{name}");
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
