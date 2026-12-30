//! Pin tables in package order, independent of CERN's drawing order.
use super::{Fixture, Path, Point, check_amplifier_wires, files, library_symbol, placement};
use tiara_parts::drawing::{Drawing, Geometry};

const RUN: &str = "OUT- NC ~{PD} IN+ VS- IN- VOCM NC OUT+ VS+";
const RGT: &str = "NC Vin- Vout+ CM Vs+ Vs+ Vs+ Vs+ CM Vout- Vin+ ~{PD} Vs- Vs- Vs- Vs- EP";

// The alternate diagrams exchange vertical order on both sides of the amplifier.
const MIRRORED: &[(&str, &str)] = &[
    (
        "Differential Amplifier Type1",
        "IN- VOCM V+ VOUT+ VOUT- V- NC IN+",
    ),
    (
        "Differential Amplifier Type3",
        "IN- VOCM Vs+ VOUT+ VOUT- Vs- ~{PD} IN+",
    ),
    (
        "Differential Amplifier Type4",
        "IN- VOCM V+ VOUT+ VOUT- V- NC IN+ Exposed_Pad",
    ),
    (
        "Differential Amplifier Type5",
        "IN- VOCM V+ VOUT+ VOUT- V- EN IN+ Exposed_Pad",
    ),
    (
        "Differential Amplifier Type6",
        "IN- VOCM V+ VOUT+ VOUT- V- ~{SHDN} IN+ Exposed_Pad",
    ),
    (
        "Differential Amplifier Type7",
        "IN- VOCM V+ VOUT+ VOUT- V- ~{SHDN} IN+",
    ),
    ("LMH6552MA", "IN- VCM V+ VOUT+ VOUT- V- EN IN+"),
    ("LMP8350MA", "IN- VOCM V+ VOUT+ VOUT- V- EN IN+"),
    ("PTHS2630", "VIN- VOCM VCC+ VOUT+ VOUT- VCC- ~{PD} VIN+"),
    (
        "MAX44205AUB+",
        "IN- VOCM V+ VCLPH VOUT+ VOUT- VCLPL V- ~{SHDN} IN+ GND",
    ),
    ("THS4541IRUN", RUN),
    ("THS4551IRUN", RUN),
];

const SINGLE: &[(&str, &str)] = &[
    (
        "Differential Amplifier Type2",
        "+IN -Vs ~{PD} REF FB OUT +Vs -IN",
    ),
    ("THS4508", RGT),
    ("THS4520", RGT),
    (
        "THS4511-SP",
        "Vs- Vs- NC Vin- Vout+ CM Vs+ Vs+ Vs+ Vs+ CM Vout- Vin+ ~{PD} Vs- Vs-",
    ),
    (
        "THS4541IRGT",
        "FB- Vin+ Vin- FB+ Vs+ Vs+ Vs+ Vs+ VOCM Vout+ Vout- ~{PD} Vs- Vs- Vs- Vs- EP",
    ),
];

// TI SBOS458H p. 6. The four channels run in opposite order on the two rows.
const QUAD: &str = "~{PD} IN+ IN- VOCM Vs- ~{PD} IN+ IN- VOCM Vs- ~{PD} IN+ IN- VOCM Vs- \
    ~{PD} IN+ IN- VOCM Vs+ VOUT+ VOUT- Vs- Vs- Vs+ VOUT+ VOUT- Vs- Vs- \
    Vs+ VOUT+ VOUT- Vs- Vs- Vs+ VOUT+ VOUT- Vs-";
const QUAD_UNITS: &[&[usize]] = &[
    &[1, 2, 3, 4, 35, 36, 37, 38],
    &[6, 7, 8, 9, 30, 31, 32, 33],
    &[11, 12, 13, 14, 25, 26, 27, 28],
    &[16, 17, 18, 19, 20, 21, 22, 23],
    &[5, 10, 15, 24, 29, 34],
];

fn role(label: &str) -> &'static str {
    match label {
        "NC" => "no_connect",
        "EP" | "Exposed_Pad" => "passive",
        "V+" | "V-" | "Vs+" | "Vs-" | "+Vs" | "-Vs" | "VCC+" | "VCC-" | "VS+" | "VS-" | "GND" => {
            "power_in"
        }
        "VOUT+" | "VOUT-" | "OUT+" | "OUT-" | "Vout+" | "Vout-" | "OUT" | "FB+" | "FB-" => "output",
        _ => "input",
    }
}

fn check_marks(name: &str, body: &Drawing, supply: bool) {
    let mut frames = 0;
    let mut gains = 0;
    let mut signs = 0;
    for graphic in &body.artwork.graphics {
        match &graphic.geometry {
            Geometry::Polyline { points } => match points.as_slice() {
                [a, b, c, d, end]
                    if a == end && a[1] == b[1] && b[0] == c[0] && c[1] == d[1] && d[0] == a[0] =>
                {
                    frames += 1;
                }
                [a, b, c, d]
                    if a == d
                        && a[0] == c[0]
                        && b[0] > a[0]
                        && b[1] == i32::midpoint(a[1], c[1]) =>
                {
                    gains += 1;
                }
                _ => panic!("{name} unexpected IEC strokes"),
            },
            Geometry::Text { label } if matches!(label.value.as_str(), "+" | "-") => {
                let angle = if label.at[0] < 5_080_000 { 0 } else { 180 };
                assert!(
                    body.pins.iter().any(|p| p.angle == angle
                        && p.position_nm[1] == label.at[1]
                        && p.name.ends_with(&label.value)),
                    "{name} mismatched polarity"
                );
                signs += 1;
            }
            _ => {}
        }
    }
    assert_eq!(frames, 1, "{name}");
    assert_eq!(gains, usize::from(!supply), "{name}");
    assert_eq!(
        signs,
        if supply || name == "Differential Amplifier Type2" {
            0
        } else {
            4
        },
        "{name}"
    );
}

#[test]
fn differential_amplifiers_keep_pin_maps_in_both_styles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/cern/SchLib/Operational Amplifiers.kicad_sym");
    let items = files::load(&path, None)?;
    for (name, map) in MIRRORED
        .iter()
        .flat_map(|&(id, map)| [(id.to_owned(), map), (format!("{id} [alt]"), map)])
        .chain(SINGLE.iter().map(|&(id, map)| (id.to_owned(), map)))
        .chain([("THS4524".to_owned(), QUAD)])
    {
        let item = items.iter().find(|i| i.name == name).ok_or(&name)?;
        let labels = map.split_whitespace().collect::<Vec<_>>();
        let pads = (1..=labels.len()).collect::<Vec<_>>();
        let single = [pads.as_slice()];
        let units = if name == "THS4524" {
            QUAD_UNITS
        } else {
            &single
        };
        for (index, &unit) in units.iter().enumerate() {
            let mut first = None;
            let bonds: &[&[&str]] = if index == 4 {
                &[&["5", "10", "15", "24", "29", "34"]]
            } else {
                &[]
            };
            for style in [1, 2] {
                let entry = placement(item, (index + 1).try_into().map_err(|_| "unit")?, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or(&name)?;
                assert_eq!(body.pins.len(), unit.len(), "{name}");
                let mut nc = 0;
                for &pad in unit {
                    let p = body.terminal(&pad.to_string()).ok_or(&name)?;
                    let label = labels[pad - 1];
                    assert_eq!(p.name, label, "{name} pad {pad}");
                    assert_eq!(p.electrical, role(label), "{name} pad {pad}");
                    assert!(!p.hidden, "{name} pad {pad}");
                    nc += usize::from(label == "NC");
                }
                if style == 2 {
                    check_marks(&name, body, index == 4);
                }
                let places = part
                    .pin_places()
                    .into_iter()
                    .map(|(pad, at)| (pad.to_owned(), at))
                    .collect::<Vec<_>>();
                assert_eq!(
                    first.get_or_insert_with(|| places.clone()),
                    &places,
                    "{name}"
                );
                check_amplifier_wires(&fixture, &mut editor, part, bonds, nc)?;
            }
        }
    }
    Ok(())
}
