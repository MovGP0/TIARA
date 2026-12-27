use super::{Asset, Fixture, files, wiring::probe_unit};
use std::path::Path;

#[test]
fn cern_fasteners_preserve_numbered_lands_and_guide_contacts() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-fasteners.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Fasteners & Fixings.kicad_sym");
    let items = files::load(&file, None)?;
    assert_eq!(items.len(), 60);
    let mut totals = (0, 0);
    for item in items {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        let name = item.name.as_str();
        assert!(symbol.include_in_bom && symbol.on_board, "{name}");
        if symbol.pins.is_empty() {
            continue;
        }
        let expected: &[&str] = match name {
            "Bush1" | "ETTINGER_05.60.422_h" | "Threaded Shank" => &["1", "1"],
            "CPCI-S Guide" | "Cable Clamp Type3" | "PCB Guide" => &["1", "2"],
            "Isolator" => &["1", "2", "3"],
            _ => &["1"],
        };
        let mut pads: Vec<_> = symbol.pins.iter().map(|pin| pin.number.as_str()).collect();
        pads.sort_unstable();
        assert_eq!(pads, expected, "{name}");
        assert!(
            symbol.pins.iter().all(|pin| pin.electrical == "passive"),
            "{name}"
        );
        let (probes, _) = probe_unit(&item, 1, 1, &[], &saved)?;
        assert_eq!(probes.len(), expected.len(), "{name}");
        totals.0 += 1;
        totals.1 += probes.len();
    }
    assert_eq!(totals, (25, 33));
    Ok(())
}
