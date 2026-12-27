use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, placement};

pub(super) type PinCheck = (&'static str, &'static str, &'static str);

// One group per unit, with package pads in signal order. Commas identify
// physical pads sharing a net. Hidden NC and free pads have no endpoint.
pub(super) fn check_packages(
    channels: &[(&str, &str, &str)],
    special_pins: fn(&str) -> &'static [PinCheck],
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for &(models, units, nc) in channels {
        for name in models.split_whitespace() {
            let item = items.iter().find(|it| it.name == name).ok_or(name)?;
            let Asset::Symbol(symbol) = &item.asset else {
                return Err(name.into());
            };
            assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
            let ncs: Vec<_> = nc.split_whitespace().collect();
            for style in [1, 2] {
                let pads: Vec<_> = symbol
                    .pins
                    .iter()
                    .filter(|p| p.style == style || p.style == 0)
                    .collect();
                assert_eq!(
                    pads.len(),
                    units.split([' ', ',', '|']).count() + ncs.len(),
                    "{name}"
                );
                for n in &ncs {
                    assert!(
                        pads.iter().any(|p| p.number == *n
                            && p.hidden
                            && matches!(p.electrical.as_str(), "no_connect" | "free")),
                        "{name} {n}"
                    );
                }
                for &(number, label, role) in special_pins(name) {
                    let p = pads.iter().find(|p| p.number == number).ok_or(name)?;
                    assert_eq!(
                        (p.name.as_str(), p.electrical.as_str()),
                        (label, role),
                        "{name} pad {number}"
                    );
                }
            }
            for (unit, groups) in (1..).zip(units.split('|')) {
                let expected: Vec<_> = groups.split([' ', ',']).collect();
                let stacks: Vec<Vec<_>> = groups
                    .split_whitespace()
                    .filter(|s| s.contains(','))
                    .map(|s| s.split(',').collect())
                    .collect();
                let bonds: Vec<_> = stacks.iter().map(Vec::as_slice).collect();
                let mut original = None;
                for style in [1, 2] {
                    let mut editor = crate::Editor::default();
                    let entry = placement(item, unit, style)?;
                    let state = editor.place_model(&entry, Point::new(100, 100))?;
                    let part = &state.parts[0];
                    let pins = part.pin_places();
                    assert_eq!(pins.len(), expected.len(), "{name} {unit}");
                    assert!(
                        expected
                            .iter()
                            .all(|n| pins.iter().any(|(pad, _)| pad == n)),
                        "{name} {unit}"
                    );
                    let places: std::collections::BTreeMap<_, _> =
                        pins.iter().map(|(n, p)| ((*n).to_owned(), *p)).collect();
                    assert_eq!(
                        original.get_or_insert_with(|| places.clone()),
                        &places,
                        "{name} {unit}"
                    );
                    check_amplifier_wires(&fixture, &mut editor, part, &bonds, 0)?;
                }
            }
        }
    }
    Ok(())
}
