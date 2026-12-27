use super::{Asset, Fixture, files, wiring::probe_unit};
use std::path::Path;

#[test]
fn mechanical_contacts_and_pinless_artwork_keep_their_distinct_roles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("mechanical.tsm");
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad");
    for (library, count) in [("Mechanical", 13), ("Auxiliary_Items", 23), ("Graphic", 34)] {
        let items = files::load(&base.join(format!("{library}.kicad_sym")), None)?;
        assert_eq!(items.len(), count);
        for item in items {
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(item.name);
            };
            let name = item.name.as_str();
            assert!(!symbol.artwork.graphics.is_empty(), "{name}");
            assert!(symbol.power.is_none(), "{name}");
            if library == "Graphic" {
                assert!(!symbol.include_in_bom, "{name}");
            }
            let pads: &[&str] = match name {
                "Housing_Pad" | "MountingHole_Pad" | "Heatsink_Pad" => &["1"],
                "MountingHole_Pad_MP" => &["MP"],
                "Heatsink_Pad_2Pin" => &["1", "2"],
                "Heatsink_Pad_3Pin" => &["1", "2", "3"],
                _ => {
                    assert!(symbol.pins.is_empty(), "{name}");
                    continue;
                }
            };
            assert_eq!(library, "Mechanical");
            assert!(symbol.on_board, "{name}");
            let (_, drawing) = probe_unit(&item, 1, 1, &[], &saved)?;
            assert_eq!(drawing.pins.len(), pads.len(), "{name}");
            for number in pads {
                assert!(
                    drawing.pins.iter().any(|pin| pin.number == *number
                        && pin.electrical == "passive"
                        && !pin.hidden),
                    "{name} pad {number}"
                );
            }
        }
    }
    Ok(())
}
