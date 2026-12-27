use super::{Asset, Fixture, files, wiring::probe_groups};
use std::path::Path;
use tiara_parts::Component;

fn groups(name: &str) -> &'static [&'static [&'static str]] {
    match name {
        "Fuse Holder 2x3" => &[&["1", "2", "3"], &["4", "5", "6"]],
        "Capacitor - non polarized 1 2345" => &[&["2", "3", "4", "5"]],
        "Capacitor AVX W2L" | "Capacitor MURATA LLA" | "Capacitor TDK CLLx1A" => {
            &[&["1", "3", "5", "7"], &["2", "4", "6", "8"]]
        }
        _ => &[],
    }
}

fn check_cell(symbol: &Component) {
    for pin in &symbol.pins {
        assert_eq!(pin.electrical, "passive", "{}", symbol.name);
        let role = match pin.number.as_str() {
            "1" | "3" | "5" | "7" => "PLUS",
            "2" | "4" | "6" | "8" => "MINUS",
            "HOLE" => "HOLE",
            _ => panic!("unexpected battery pad"),
        };
        assert_eq!(pin.name, role);
    }
    if symbol.name.starts_with("Battery Holder 8 Pin") {
        assert!(
            symbol
                .field("Description")
                .contains("four separate cells, 8 pins")
        );
        assert_eq!(symbol.pins.len(), 8 * 2);
    }
}

#[test]
fn cern_passives_keep_electrodes_and_contacts_through_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-passives.tsm");
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/cern/SchLib");
    for (library, count, alternatives) in
        [("Batteries", 8, 5), ("Fuses", 10, 0), ("Capacitors", 26, 6)]
    {
        let items = files::load(&base.join(format!("{library}.kicad_sym")), None)?;
        assert_eq!(items.len(), count);
        let mut dual = 0;
        for item in items {
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(item.name);
            };
            let name = item.name.as_str();
            if library == "Batteries" {
                check_cell(symbol);
            }
            if name == "Capacitor - Variable" {
                assert!(
                    symbol
                        .pins
                        .iter()
                        .any(|p| p.number == "5" && p.hidden && p.electrical == "no_connect")
                );
            }
            if symbol.body_styles.iter().any(|s| s == "IEC 60617") {
                assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
                dual += 1;
            }
            if symbol.pins.is_empty() {
                for style in 1..=symbol.body_styles.len() {
                    assert!(
                        symbol
                            .artwork
                            .graphics
                            .iter()
                            .any(|g| g.style == 0 || usize::from(g.style) == style),
                        "{name}"
                    );
                }
                continue;
            }
            let units = symbol.pins.iter().map(|p| p.unit).max().unwrap_or(1).max(1);
            for unit in 1..=units {
                let mut first = None;
                for style in 1..=symbol.body_styles.len() {
                    let style = u16::try_from(style).map_err(|e| e.to_string())?;
                    let (probes, body) =
                        probe_groups(&item, unit, style, &[], &saved, groups(name))?;
                    if name.starts_with("EMI Filter - LCL") {
                        assert_eq!(body.pins.len(), 3);
                        assert!(body.pins.iter().all(|pin| pin.electrical == "passive"));
                    }
                    if name == "Capacitor - Variable" {
                        assert_eq!(body.pins.len(), 4);
                    }
                    if name == "Capacitor Network DIL8_4xC_Isolated" {
                        assert_eq!(units, 4);
                        assert_eq!(body.pins.len(), 2);
                        for pad in [unit, 9 - unit] {
                            assert!(body.pins.iter().any(|p| p.number == pad.to_string()));
                        }
                    }
                    if let Some(original) = &first {
                        assert_eq!(original, &probes, "{name} unit {unit}");
                    } else {
                        first = Some(probes);
                    }
                }
            }
        }
        assert_eq!(dual, alternatives, "{library}");
    }
    Ok(())
}
