use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, placement};

// One group per unit, with package pads in signal order. Commas identify
// physical pads sharing a single terminal. NC pads are checked separately.
const CHANNELS: &[(&str, &str, &str)] = &[
    ("LMH6551MA LMH6551MM", "1 8 2 4 5 3 6", "7"),
    ("LMH6733", "1 2 14 16|4 5 12 3|7 8 10 6|9,13 11,15", ""),
    (
        "LOG114AxRGV",
        "4 3 5 7 9 10 11 12 13 14 15 16 1 6,17 8",
        "2",
    ),
    ("OPA2691-14", "1 2 14 3|7 6 8 5|4 11", "9 10 12 13"),
    (
        "OPA2695xRGT",
        "15 2 13 1|6 3 8 4|9,12 10,11 17",
        "5 7 14 16",
    ),
    ("OPA2890IDGS", "10 1 9 2|6 5 7 4|3 8", ""),
    ("OPA355NA", "4 3 1 5 2 6", ""),
    (
        "OPA569DWP",
        "5 6 14,15 2 9 3 19 4 7 8 1,10,11,20,21 12,13 17,18",
        "16",
    ),
    ("OPA818xDRG", "3 4 7 2 1 5 8 9", "6"),
    ("OPA855xDSG OPA858xDSG OPA859xDSG", "3 4 6 1 8 5,9 7", "2"),
    ("THS3491xDDA", "2 3 6 8 1 4 7 9", "5"),
    ("THS4226DGQ", "2 3 1 5|8 7 9 6|4 10 11", ""),
    (
        "TLV9064xRTE",
        "16 1 15|4 3 5|9 10 8|13 12 14|2 11,17",
        "6 7",
    ),
    (
        "TLV9064SxRTE",
        "16 1 15 6|4 3 5|9 10 8 7|13 12 14|2 11,17",
        "",
    ),
];

#[test]
fn ti_amplifier_packages_keep_controls_and_power_bonds_on_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Amplifier_Operational.kicad_sym");
    let items = files::load(&path, None)?;
    for &(models, units, nc) in CHANNELS {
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
                        pads.iter()
                            .any(|p| p.number == *n && p.hidden && p.electrical == "no_connect"),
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

fn special_pins(name: &str) -> &'static [(&'static str, &'static str, &'static str)] {
    match name {
        "LMH6551MA" | "LMH6551MM" => &[
            ("2", "VCM", "input"),
            ("4", "+", "output"),
            ("5", "-", "output"),
        ],
        "LMH6733" => &[
            ("16", "~{DIS}", "input"),
            ("3", "~{DIS}", "input"),
            ("6", "~{DIS}", "input"),
        ],
        "LOG114AxRGV" => &[
            ("3", "I_{2}", "input"),
            ("4", "I_{1}", "input"),
            ("7", "COM", "input"),
            ("16", "V_{REF}", "output"),
        ],
        "OPA2691-14" => &[("3", "~{DIS_A}", "input"), ("5", "~{DIS_B}", "input")],
        "OPA2695xRGT" => &[
            ("1", "~{DIS_A}", "input"),
            ("4", "~{DIS_B}", "input"),
            ("17", "EP", "passive"),
        ],
        "OPA2890IDGS" => &[
            ("1", "+", "input"),
            ("10", "-", "input"),
            ("2", "~{DIS}", "input"),
            ("4", "~{DIS}", "input"),
        ],
        "OPA355NA" => &[("1", "", "tri_state"), ("5", "ENABLE", "input")],
        "OPA569DWP" => &[
            ("2", "POUT1", "passive"),
            ("9", "POUT2", "passive"),
            ("3", "ISET", "output"),
            ("19", "IMON", "output"),
        ],
        "OPA818xDRG" => &[
            ("1", "~{PD}", "input"),
            ("2", "FB", "output"),
            ("9", "EP", "passive"),
        ],
        "OPA855xDSG" | "OPA858xDSG" | "OPA859xDSG" => {
            &[("1", "FB", "input"), ("8", "~{PD}", "input")]
        }
        "THS3491xDDA" => &[("1", "REF", "input"), ("8", "~{PD}", "input")],
        "THS4226DGQ" => &[("5", "~{PD}", "input"), ("6", "~{PD}", "input")],
        "TLV9064SxRTE" => &[
            ("6", "~{SHDN_{12}}", "input"),
            ("7", "~{SHDN_{34}}", "input"),
            ("5", "", "tri_state"),
            ("8", "", "tri_state"),
            ("14", "", "tri_state"),
            ("15", "", "tri_state"),
        ],
        "TLV9064xRTE" => &[("6", "NC", "no_connect"), ("7", "NC", "no_connect")],
        _ => panic!("Missing pin checks for {name}"),
    }
}
