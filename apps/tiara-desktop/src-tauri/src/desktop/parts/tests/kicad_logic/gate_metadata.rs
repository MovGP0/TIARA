use super::{Asset, Path, files};

#[test]
fn gate_metadata_distinguishes_families_and_unbuffered_outputs() -> Result<(), String> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/74xGxx.kicad_sym");
    let items = files::load(&path, None)?;
    let mut unbuffered = 0;
    for item in &items {
        let Asset::Symbol(symbol) = &item.asset else {
            continue;
        };
        let name = item.name.as_str();
        let description = symbol.field("Description");
        let keywords = symbol.field("ki_keywords");
        if name == "74AHCT1GU04" || name == "74AUC1G18" {
            continue;
        }
        if name.contains("GU04") || name == "NC7SVU04P5X" {
            assert!(description.contains("unbuffered inverter"), "{name}");
            assert!(keywords.contains("unbuffered"), "{name}");
            unbuffered += 1;
        }
        if name.starts_with("74AHC") || name.starts_with("74AUC") || name.starts_with("74AUP") {
            assert!(!keywords.split_whitespace().any(|k| k == "LVC"), "{name}");
        }
    }
    assert_eq!(unbuffered, 9);
    for suffix in ["1G00", "1G02", "1G04", "1G08", "1G32", "1G86", "2G00"] {
        for (family, inputs) in [
            ("AHC", "CMOS-level input"),
            ("AHCT", "TTL-compatible input"),
        ] {
            let name = format!("74{family}{suffix}");
            let item = items
                .iter()
                .find(|it| it.name == name)
                .ok_or_else(|| name.clone())?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name);
            };
            assert!(symbol.field("Description").contains(inputs), "{name}");
            assert!(
                symbol
                    .field("ki_keywords")
                    .split_whitespace()
                    .any(|k| k == family),
                "{name}"
            );
        }
    }
    Ok(())
}
