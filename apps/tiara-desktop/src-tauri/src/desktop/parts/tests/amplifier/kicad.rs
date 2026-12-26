use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, library_symbol, placement};

#[test]
fn kicad_amplifiers_keep_wiring_and_package_pins_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    for (lib, minimum) in [
        ("Amplifier_Buffer", 12),
        ("Amplifier_Difference", 18),
        ("Amplifier_Instrumentation", 42),
    ] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../libraries/kicad/{lib}.kicad_sym"));
        let mut reviewed = 0;
        for item in files::load(&path, None)? {
            let Asset::Symbol(component) = &item.asset else {
                continue;
            };
            if !component
                .body_styles
                .iter()
                .any(|label| label == "IEC 60617")
            {
                continue;
            }
            let name = item.name.as_str();
            assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
            let units = match name {
                "ADA4940-2" => 4,
                "AD8231" => 3,
                "ADA4938-1" | "ADA4940-1xCP" | "THS4551xRGT" => 2,
                _ => 1,
            };
            assert_eq!(
                component.pins.iter().map(|p| p.unit).max(),
                Some(units),
                "{name}"
            );
            for style in [1, 2] {
                check_package(component, name, style);
            }
            for unit in 1..=units {
                let mut endpoints = None;
                for style in [1, 2] {
                    let entry = placement(&item, unit, style)?;
                    let mut editor = crate::Editor::default();
                    let state = editor.place_model(&entry, Point::new(100, 100))?;
                    let part = &state.parts[0];
                    let body = library_symbol::embedded(part).ok_or("lost amplifier")?;
                    assert_eq!(body.style, style, "{name}");
                    let places: std::collections::BTreeMap<_, _> = part
                        .pin_places()
                        .into_iter()
                        .map(|(n, at)| (n.to_owned(), at))
                        .collect();
                    assert_eq!(
                        &places,
                        endpoints.get_or_insert_with(|| places.clone()),
                        "{name} unit {unit}"
                    );
                    check_amplifier_wires(
                        &fixture,
                        &mut editor,
                        part,
                        connected_pads(name, unit),
                        0,
                    )?;
                }
            }
            reviewed += 1;
        }
        assert!(reviewed >= minimum, "{lib}");
    }
    Ok(())
}

// The pad groups come from the individual package drawings. The LM6321N
// plastic DIP and LM6321H metal can have different supply and signal pads.
fn connected_pads(name: &str, unit: u16) -> &'static [&'static [&'static str]] {
    match (name, unit) {
        ("BUF802", 1) => &[&["5", "8"]],
        ("LM6321N", 1) => &[&["1", "4", "5", "8"]],
        ("LM6321M", 1) => &[&["1", "2", "3", "6", "7", "8", "9", "13", "14"]],
        ("AD8264", 1) => &[&["12", "39", "41"], &["16", "35"], &["17", "34"]],
        ("AD8475ACPZ", 1) => &[
            &["1", "16"],
            &["4", "5"],
            &["6", "7", "8"],
            &["13", "14", "15"],
        ],
        ("ADA4938-1" | "ADA4940-1xCP" | "THS4551xRGT", 2) => {
            &[&["5", "6", "7", "8"], &["13", "14", "15", "16"]]
        }
        ("ADA4940-2", 3) => &[&["3", "4"], &["21", "22"]],
        ("ADA4940-2", 4) => &[&["9", "10"], &["15", "16"]],
        ("INA327" | "INA821xDRG", 1) => &[&["5", "9"]],
        _ => &[],
    }
}

fn check_package(component: &tiara_parts::Component, name: &str, style: u16) {
    let pins: Vec<_> = component.pins.iter().filter(|p| p.style == style).collect();
    let check = |number: &str, label: &str, role: &str| {
        let p = pins
            .iter()
            .find(|p| p.number == number)
            .unwrap_or_else(|| panic!("{name} pad {number}"));
        assert_eq!(p.name, label, "{name} pad {number}");
        assert_eq!(p.electrical, role, "{name} pad {number}");
    };
    for p in &pins {
        if p.electrical == "no_connect" {
            assert!(p.hidden && p.name == "NC", "{name} pad {}", p.number);
        }
    }
    match name {
        "LM6321N" => {
            check("2", "IN", "input");
            check("3", "NC", "no_connect");
            check("4", "V-", "power_in");
            check("6", "V+", "power_in");
            check("7", "OUT", "output");
        }
        "LM6321H" | "LH0002H" => {
            check("8", "IN", "input");
            check("4", "OUT", "output");
        }
        "BUF634AxDDA" | "BUF634AxDRB" => {
            check("9", "EP/V-", "power_in");
            assert!(component.field("Datasheet").ends_with("/buf634a.pdf"));
        }
        "BUF802" => {
            check("6", "AUX_BIAS", "power_in");
            check("17", "EP", "passive");
        }
        "AD8264" => {
            check("18", "OFS4", "input");
            check("1", "IPN1", "input");
            check("41", "COMM", "passive");
        }
        "AD8475ACPZ" => {
            check("9", "VOCM", "input");
            check("10", "+OUT", "output");
            check("11", "-OUT", "output");
        }
        "ADA4940-2" => {
            check("3", "VS1+", "power_in");
            check("15", "VS2-", "power_in");
            check("23", "-FB1", "output");
            check("8", "+FB2", "output");
        }
        "ADA4938-1" | "ADA4940-1xCP" | "THS4551xRGT" => {
            check("1", "-FB", "output");
            check("4", "+FB", "output");
            check("10", "+OUT", "output");
            check("11", "-OUT", "output");
        }
        "AD8230" => check("7", "RG", "input"),
        "AD8231" => {
            check("8", "OUTB", "output");
            check("10", "OUTA", "output");
            check("13", "~{CS}", "input");
        }
        "INA327" => {
            check("5", "V+", "passive");
            check("9", "V+", "power_in");
            check("6", "EN", "input");
        }
        "LTC1100xSW" => {
            check("3", "G=10", "passive");
            check("14", "G=10", "passive");
        }
        _ if name.starts_with("AD623") => {
            check("1", "-RG", "passive");
            check("8", "+RG", "passive");
            check("5", "REF", "input");
        }
        _ if name.starts_with("AD842")
            || name.starts_with("INA82")
            || name.starts_with("INA849") =>
        {
            check("2", "RG", "passive");
            check("3", "RG", "passive");
            check("6", "REF", "input");
            check("7", "OUT", "output");
        }
        _ => (),
    }
}
