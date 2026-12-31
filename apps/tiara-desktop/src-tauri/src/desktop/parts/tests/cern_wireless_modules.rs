use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Geometry};

#[test]
fn feather_header_and_stemma_labels_are_not_host_connections() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let item = find(&items, "PCBM_ADAFRUIT_ESP32-S2_FEATHER")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert!(
        symbol.pins.is_empty()
            && symbol.exclude_from_sim
            && symbol.on_board
            && symbol.include_in_bom
    );
    let fixture = Fixture::new()?;
    for style in [1, 2] {
        let (_, body) = probe_unit(item, 1, style, &[], &fixture.0.join("feather.tsm"))?;
        assert!(body.pins.is_empty() && body.supplies.is_empty());
        let labels: Vec<_> = body
            .artwork
            .graphics
            .iter()
            .filter_map(|g| match &g.geometry {
                Geometry::Text { label } => Some(label.value.as_str()),
                _ => None,
            })
            .collect();
        for label in [
            "USB-C",
            "DEBUG_TX/GPIO43",
            "STEMMA QT",
            "VSENSOR",
            "ESP32-S2",
            "Feather",
        ] {
            assert!(labels.contains(&label), "{label}");
        }
        for signal in ["SCL/GPIO4", "SDA/GPIO3"] {
            assert_eq!(labels.iter().filter(|&&s| s == signal).count(), 2);
        }
        let mut positions = labels
            .iter()
            .filter_map(|s| s.parse::<u16>().ok())
            .collect::<Vec<_>>();
        positions.sort_unstable();
        let mut expected = (1..=28).chain(1..=4).collect::<Vec<_>>();
        expected.sort_unstable();
        assert_eq!(positions, expected);
    }
    Ok(())
}

fn esp32(body: &Drawing, external: bool) -> Result<(), String> {
    check(body, "6", "IO34", "input")?;
    check(body, "7", "IO35", "input")?;
    check(body, "32", "NC", "no_connect")?;
    for (k, name) in [
        ("17", "FLASH_SD2"),
        ("18", "FLASH_SD3"),
        ("19", "FLASH_CMD"),
        ("20", "FLASH_CLK"),
        ("21", "FLASH_SD0"),
        ("22", "FLASH_SD1"),
    ] {
        check(body, k, if external { name } else { "NC" }, "no_connect")?;
    }
    if external {
        check(body, "27", "NC", "no_connect")?;
        check(body, "28", "NC", "no_connect")?;
    } else {
        check(body, "27", "IO16/PSRAM", "no_connect")?;
        check(body, "28", "IO17", "bidirectional")?;
    }
    Ok(())
}

fn radio(body: &Drawing) -> Result<(), String> {
    for k in ["2", "19", "20"] {
        check(body, k, "NC", "no_connect")?;
    }
    check(body, "3", "gSPI_SCLK", "input")?;
    check(body, "9", "gSPI_CS", "input")?;
    check(body, "10", "nIRQ", "output")?;
    check(body, "13", "BLUETOOTH_ON", "input")?;
    check(body, "16", "VIN", "power_in")?;
    for p in &body.pins {
        assert_eq!(
            p.shape,
            match p.number.as_str() {
                "3" => "clock",
                "9" => "inverted",
                _ => "line",
            }
        );
    }
    Ok(())
}

#[test]
fn wireless_module_terminals_keep_their_roles_and_wire_sites_after_reload() -> Result<(), String> {
    let items = library("PCB Modules")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("wireless.tsm");
    for (name, count) in [
        ("AI-THINKER_ESP-01", 8),
        ("ESP-WROOM-02", 19),
        ("ESP32-WROOM-32E-NxR2", 39),
        ("ESP32-WROVER-I", 39),
        ("RASPBERRY_PI_PICO_W", 40),
        ("RASPBERRY_PI_RADIO_MODULE_2", 21),
    ] {
        let item = find(&items, &format!("PCBM_{name}"))?;
        let (ends, a) = probe_unit(item, 1, 1, &[], &saved)?;
        let (other, b) = probe_unit(item, 1, 2, &[], &saved)?;
        assert_eq!(ends, other);
        assert_eq!(a.pins, b.pins);
        assert_eq!(b.pins.len(), count);
        assert!(b.bonds.is_empty() && b.supplies.is_empty());
        for id in 1..=count {
            assert!(b.terminal(&id.to_string()).is_some(), "{name} pin {id}");
        }
        match name {
            "AI-THINKER_ESP-01" => {
                check(&b, "4", "RXD", "bidirectional")?;
                check(&b, "5", "TXD", "bidirectional")?;
                check(&b, "7", "~{RST}", "input")?;
            }
            "ESP-WROOM-02" => {
                check(&b, "15", "~{RST}", "input")?;
                check(&b, "16", "TOUT", "input")?;
                check(&b, "19", "P_GND", "power_in")?;
            }
            "ESP32-WROOM-32E-NxR2" => esp32(&b, false)?,
            "ESP32-WROVER-I" => esp32(&b, true)?,
            "RASPBERRY_PI_PICO_W" => {
                check(&b, "13", "GND", "power_in")?;
                check(&b, "33", "AGND", "power_in")?;
                check(&b, "36", "3V3", "power_out")?;
                check(&b, "37", "3V3_EN", "input")?;
            }
            _ => radio(&b)?,
        }
    }
    Ok(())
}
