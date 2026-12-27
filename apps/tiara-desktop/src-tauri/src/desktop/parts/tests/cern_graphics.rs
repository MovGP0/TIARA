use super::{Asset, Fixture, files, wiring::probe_unit};
use std::path::Path;
use tiara_parts::drawing::{Fill, Geometry};

#[test]
fn cern_schematic_graphics_preserve_contact_counts_and_annotations() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-connectors.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Graphical Shematic Symbol.kicad_sym");
    let items = files::load(&file, None)?;
    assert_eq!(items.len(), 58);
    let mut totals = (0, 0, 0);
    for item in items {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        let name = item.name.as_str();
        if symbol.field("Reference").is_empty() {
            assert!(symbol.pins.is_empty(), "{name}");
            assert!(
                symbol.exclude_from_sim && !symbol.on_board && !symbol.include_in_bom,
                "{name}"
            );
            if name == "Signal Triangular" {
                assert_eq!(symbol.field("Description"), "Triangular Signal");
            }
            if let Some(tail) = name.strip_prefix("Cable Coax ") {
                let (n, _) = tail.split_once("Conductor").ok_or("cable name")?;
                let count = symbol.artwork.graphics.iter().filter(|g| {
                    matches!(&g.geometry, Geometry::Polyline { points }
                        if matches!(points.as_slice(), [[0, y], [x, other]] if *x < 0 && y == other))
                }).count();
                assert_eq!(count.to_string(), n, "{name}");
            }
            totals.0 += 1;
            continue;
        }
        let count = name
            .split_whitespace()
            .nth(1)
            .ok_or("connector name")?
            .parse::<i32>()
            .map_err(|why| why.to_string())?;
        if !name.ends_with(" [alt]") {
            assert!(symbol.pins.is_empty(), "{name}");
            totals.1 += 1;
            continue;
        }
        let (_, drawing) = probe_unit(&item, 1, 1, &[], &saved)?;
        let dots: Vec<_> = symbol
            .artwork
            .graphics
            .iter()
            .filter(|g| matches!(g.geometry, Geometry::Circle { .. }))
            .collect();
        assert_eq!(i32::try_from(dots.len()), Ok(count), "{name}");
        assert_eq!(drawing.pins.len(), dots.len(), "{name}");
        for n in 1..=count {
            let pin = drawing.terminal(&n.to_string()).ok_or("missing contact")?;
            let row = if count == 19 { n } else { (n + 1) / 2 };
            let left = count == 19 || n % 2 == 1;
            let y = -2_540_000 * row;
            let x = if left { -5_080_000 } else { 12_700_000 };
            assert_eq!(pin.position_nm, [x, y], "{name} pad {n}");
            assert_eq!(pin.electrical, "passive");
            let center = [if left { 2_286_000 } else { 5_334_000 }, y];
            let dot = dots
                .iter()
                .find(|g| matches!(g.geometry, Geometry::Circle { center: at, .. } if at == center))
                .ok_or("missing marker")?;
            assert_eq!(
                dot.fill,
                if name.contains("Female") {
                    Fill::None
                } else {
                    Fill::Outline
                }
            );
        }
        totals.2 += 1;
    }
    assert_eq!(totals, (38, 10, 10));
    Ok(())
}
