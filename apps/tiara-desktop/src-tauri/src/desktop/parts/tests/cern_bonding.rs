use super::{Asset, Fixture, files, wiring::probe_unit};
use std::path::Path;
use tiara_parts::Component;

fn check_rails(symbol: &Component) -> Result<(), String> {
    // CERN MALTA powering diagram, pad numbers 490 through 575.
    for n in 490..=575 {
        let pin = symbol
            .pins
            .iter()
            .find(|p| p.number == format!("D{n}"))
            .ok_or("missing rail")?;
        let rail = if n % 2 == 0 { "LVDD" } else { "LVSS" };
        if symbol.name.ends_with("V0") {
            assert_eq!(pin.name, format!("{rail}_BOT_{}", (n - 490) / 2 + 1));
        } else {
            assert_eq!(pin.name, rail);
        }
        assert_eq!(pin.electrical, "power_in");
    }
    Ok(())
}

#[test]
fn cern_bonding_preserves_die_pads_and_supply_domains() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("cern-bonding.tsm");
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Bonding.kicad_sym");
    let items = files::load(&file, None)?;
    assert_eq!(items.len(), 19);
    let mut totals = (0, 0, 0);
    for item in items {
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name);
        };
        let name = item.name.as_str();
        // The shared leads test exercises the reduced variant's 39 stacked pairs.
        if name == "CERN_FBCM2023_REDUCED" {
            assert_eq!(symbol.pins.len(), 88);
            continue;
        }
        match name {
            "CERN_MALTA_V0" | "CERN_MALTA_V2" => check_rails(symbol)?,
            "CERN_FBCM2023" => {
                let pads: std::collections::BTreeMap<_, _> = symbol
                    .pins
                    .iter()
                    .map(|p| (p.number.as_str(), p.name.as_str()))
                    .collect();
                assert_eq!(pads.len(), 86);
                assert_eq!(pads["22"], "VDDA");
                assert_eq!(pads["23"], "AMUX");
                assert!((1..=86).all(|n| pads.contains_key(n.to_string().as_str())));
            }
            "CERN_TC956_0" => assert!(symbol.field("Description").contains("NMOS")),
            "CERN_TE301_Z" => assert!(symbol.field("Description").contains("TID")),
            _ => {}
        }
        for pin in &symbol.pins {
            if pin.name == "NC" {
                assert_eq!(pin.electrical, "no_connect");
                totals.2 += 1;
            }
        }
        let units = symbol
            .pins
            .iter()
            .map(|p| p.unit)
            .max()
            .ok_or("no bonding pins")?;
        for unit in 1..=units {
            let (probes, _) = probe_unit(&item, unit, 1, &[], &saved)
                .map_err(|why| format!("{name} unit {unit} - {why}"))?;
            totals.0 += 1;
            totals.1 += probes.len();
        }
    }
    assert_eq!(totals, (34, 2559, 8));
    Ok(())
}
