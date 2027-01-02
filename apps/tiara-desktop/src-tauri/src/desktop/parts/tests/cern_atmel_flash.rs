use super::super::reference::iec_prefix;
use super::cern::{check, find, labels, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture};
use tiara_parts::drawing::Drawing;

// SOIC and CASON use ascending lead order. UBGA is the top view.
const SO8: &str = "/CS SO /WP GND SI SCK /HOLD VCC";
const SO16: &str = "/HOLD VCC NC NC NC NC /CS SO /WP GND NC NC NC NC SI SCK";
const UBGA: &str = "SCK GND VCC /CS NC /WP SO SI /HOLD";
const CASON: &str = "SI SCK /RESET /CS /WP VCC GND SO";
const BALLS: &str = "A1 A2 A3 B1 B2 B3 C1 C2 C3";

fn contacts(body: &Drawing, map: &str, dual: Option<(&str, &str, &str)>) -> Result<(), String> {
    let pads: Vec<_> = if map == UBGA {
        BALLS.split_ascii_whitespace().map(str::to_owned).collect()
    } else {
        (1..=map.split_ascii_whitespace().count())
            .map(|n| n.to_string())
            .collect()
    };
    assert_eq!(body.pins.len(), pads.len());
    for (pad, default) in pads.iter().zip(map.split_ascii_whitespace()) {
        let (sig, role) = match (default, dual) {
            ("SI", Some((si, _, _))) => (si, "bidirectional"),
            ("SO", Some((_, so, mode))) => (so, mode),
            ("SO", None) => ("SO", "tri_state"),
            ("VCC" | "GND", _) => (default, "power_in"),
            ("NC", _) => (default, "no_connect"),
            _ => (default.trim_start_matches('/'), "input"),
        };
        check(body, pad, sig, role)?;
        let pin = body.terminal(pad).ok_or("lost serial memory contact")?;
        let shape = if default.starts_with('/') {
            "inverted"
        } else if sig == "SCK" {
            "clock"
        } else {
            "line"
        };
        assert_eq!(pin.shape, shape, "{sig} {pad}");
        assert!(!pin.hidden);
        assert_eq!(pin.length_nm, 5_080_000);
    }
    Ok(())
}

#[test]
fn cern_atmel_serial_flash_checks_nc_leads_and_dual_read_directions() -> Result<(), String> {
    let items = library("Logic")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("atmel-spi.tsm");
    for (name, map, size, mode, dual) in [
        ("AT25DF041A-SSH", SO8, "512K×8", "SPI", None),
        (
            "AT25DF041B-SSHN",
            SO8,
            "512K×8",
            "SPI ×1/×2",
            Some(("IO0", "IO1", "bidirectional")),
        ),
        ("AT25DF321-S3U", SO16, "4M×8", "SPI", None),
        (
            "AT25DF321A-CC",
            UBGA,
            "4M×8",
            "SPI ×1/×2",
            Some(("SIO", "SOI", "bidirectional")),
        ),
        (
            "AT25DN512C",
            SO8,
            "64K×8",
            "SPI ×2 READ",
            Some(("IO0", "IO1", "tri_state")),
        ),
        ("AT25F512B-SSH", SO8, "64K×8", "SPI", None),
        ("AT26DF081A", SO8, "1M×8", "SPI", None),
        ("AT45DB642D-CNU", CASON, "64 Mbit", "SPI", None),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert_eq!(iec_prefix(symbol), Some("CFA"), "{name}");
        let [si, so] = if map == UBGA {
            ["C2", "C1"]
        } else {
            ["5", "2"]
        };
        for choice in std::iter::once(None).chain(dual.map(Some)) {
            let functions = if choice.is_some() {
                vec![(si.to_owned(), 1), (so.to_owned(), 1)]
            } else {
                vec![]
            };
            let (wires, standard) = probe_groups(item, 1, 1, &functions, &saved, &[])?;
            let (connections, iec) = probe_groups(item, 1, 2, &functions, &saved, &[])?;
            assert_eq!(wires, connections, "{name}");
            for body in [&standard, &iec] {
                contacts(body, map, choice)?;
            }
            let texts = labels(&iec);
            let kind = if map == CASON {
                "DataFlash"
            } else {
                "NOR FLASH"
            };
            for m in [kind, mode, size] {
                assert!(texts.contains(&m), "{name} {m}");
            }
        }
    }
    Ok(())
}
