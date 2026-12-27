use super::{Asset, Fixture, files, wiring::probe_unit};
use std::path::Path;
use tiara_parts::{Component, drawing::Geometry};

fn check_template(symbol: &Component) {
    let labels: Vec<_> = symbol
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    let text = labels.join("\n");
    assert!(!text.contains("${OHL_") && !text.contains("=OHL_"));
    assert!(text.contains("OHL-W v2.0+"));
    if symbol.name == "CERN_OHL" {
        assert!(text.contains("SATISFACTORY QUALITY"));
        assert!(text.contains("Copyright CERN ${YEAR}"));
        assert!(text.contains("Please see the CERN OHL v2.0 for applicable conditions."));
    } else {
        assert!(text.contains("Source location: https://ohwr.org/project/xxxx/wiki"));
    }
}

fn check_numbers(symbol: &Component, count: usize) {
    assert_eq!(symbol.pins.len(), count);
    for pad in 1..=count {
        let n = pad.to_string();
        assert!(
            symbol.pins.iter().any(|p| p.number == n && p.name == n),
            "{} pad {n}",
            symbol.name
        );
    }
}

#[test]
fn cern_mechanical_contacts_and_templates_keep_pad_identity() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-mechanical.tsm");
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/cern/SchLib");
    for (library, count, expected) in [
        ("Heat-Sinks", 13, (6, 13)),
        ("Metal Screening Box", 25, (31, 301)),
        ("Pads", 24, (20, 57)),
    ] {
        let items = files::load(&base.join(format!("{library}.kicad_sym")), None)?;
        assert_eq!(items.len(), count);
        let mut totals = (0, 0);
        for item in items {
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(item.name);
            };
            let name = item.name.as_str();
            assert_eq!(
                symbol.include_in_bom,
                !matches!(
                    name,
                    "Heat Sink No Pad (No BOM)"
                        | "Single SMD Pad NOBOM"
                        | "CERN_OHL"
                        | "CERN_OHL_BIS"
                ),
                "{name}"
            );
            match name {
                "CERN_OHL" | "CERN_OHL_BIS" => {
                    assert!(symbol.pins.is_empty() && symbol.exclude_from_sim && !symbol.on_board);
                    check_template(symbol);
                }
                "TC2030-MCP" | "TC2030-MCP [alt]" => check_numbers(symbol, 6),
                "TC2050-IDC" | "TC2050-IDC [alt]" => {
                    check_numbers(symbol, 10);
                    assert!(!symbol.field("Description").contains("TC2030"));
                }
                "Metal Screening Box - 4x11 pins" => {
                    check_numbers(symbol, 4 * 11);
                    assert!(symbol.field("Description").contains("44 (4x11)"));
                }
                "Single Bonding Pad" => assert!(symbol.pins.iter().any(|pin| pin.number == "L")),
                _ => {}
            }
            if symbol.pins.is_empty() {
                continue;
            }
            let units = symbol
                .artwork
                .graphics
                .iter()
                .map(|g| g.unit)
                .chain(symbol.pins.iter().map(|p| p.unit))
                .max()
                .unwrap_or(1)
                .max(1);
            for unit in 1..=units {
                let (probes, _) = probe_unit(&item, unit, 1, &[], &saved)?;
                totals.0 += 1;
                totals.1 += probes.len();
            }
        }
        assert_eq!(totals, expected, "{library}");
    }
    Ok(())
}
