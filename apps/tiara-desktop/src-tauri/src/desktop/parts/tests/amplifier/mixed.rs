//! Power management and analogue interface parts.
//!
//! Check the embedded pin roles, contacts and graphics after placement.
mod drivers;
mod interface;
mod lvds;

use super::{Asset, Fixture, Path, Point, check_amplifier_wires, files, library_symbol, placement};
use std::collections::{BTreeMap, BTreeSet};
use tiara_parts::drawing::{Drawing, Geometry};

const STANDARD: u16 = 1;
const IEC: u16 = 2;

/// Number, name and electrical role.
type Pin<'a> = (&'a str, &'a str, &'a str);

struct Unit {
    pins: &'static [Pin<'static>],
    labels: &'static [&'static str],
    absent: &'static [&'static str],
    /// One direction mark for each amplifier unit.
    triangles: usize,
}

const MAX_PINS: &[Pin<'static>] = &[
    ("1", "OUT", "open_collector"),
    ("2", "RS+", "input"),
    ("3", "RS-", "input"),
    ("4", "SET", "input"),
    ("5", "GND", "power_in"),
    ("6", "SCL", "input"),
    ("7", "SDA", "bidirectional"),
    ("8", "A1", "input"),
    ("9", "A0", "input"),
    ("10", "V_{CC}", "power_in"),
];

const MAX9611: &[Unit] = &[Unit {
    pins: MAX_PINS,
    labels: &["ADC", "UCOMP", "X = 2.5 ΔRS", "Y = SET", "X > Y"],
    absent: &["X < Y"],
    triangles: 0,
}];

const MAX9612: &[Unit] = &[Unit {
    pins: MAX_PINS,
    labels: &["ADC", "UCOMP", "X = 2.5 ΔRS", "Y = SET", "X < Y"],
    absent: &["X > Y"],
    triangles: 0,
}];

const TSM102: &[Unit] = &[
    Unit {
        pins: &[
            ("1", "", "open_collector"),
            ("2", "-", "input"),
            ("3", "+", "input"),
        ],
        labels: &["UCOMP", "X", "Y", "X > Y"],
        absent: &["X < Y"],
        triangles: 0,
    },
    Unit {
        pins: &[
            ("5", "+", "input"),
            ("6", "-", "input"),
            ("7", "", "output"),
        ],
        labels: &[],
        absent: &["UCOMP", "X > Y", "X < Y"],
        triangles: 1,
    },
    Unit {
        pins: &[
            ("10", "", "output"),
            ("11", "-", "input"),
            ("12", "+", "input"),
        ],
        labels: &[],
        absent: &["UCOMP", "X > Y", "X < Y"],
        triangles: 1,
    },
    Unit {
        pins: &[
            ("14", "+", "input"),
            ("15", "-", "input"),
            ("16", "", "open_collector"),
        ],
        labels: &["UCOMP", "X", "Y", "X > Y"],
        absent: &["X < Y"],
        triangles: 0,
    },
    Unit {
        pins: &[
            ("4", "V+", "power_in"),
            ("8", "REF", "input"),
            ("9", "K", "passive"),
            ("13", "V-", "power_in"),
        ],
        labels: &["REF", "K"],
        absent: &["UCOMP", "X > Y", "X < Y"],
        triangles: 0,
    },
];

const DEVICES: &[(&str, &[Unit])] = &[
    ("MAX9611", MAX9611),
    ("MAX9612", MAX9612),
    ("TSM102", TSM102),
    ("TSM102A", TSM102),
];

fn check_shape<'a>(
    name: &str,
    shapes: impl Iterator<Item = &'a Geometry>,
    expected: &Unit,
    context: &str,
) {
    let input_heights = match name {
        "TSM102" | "TSM102A" => Some((2_540_000, -2_540_000)),
        "LM306" => Some((-12_700_000, -17_780_000)),
        "LM306 [alt]" => Some((-17_780_000, -12_700_000)),
        "LM361M" => Some((-10_160_000, -12_700_000)),
        _ => None,
    };
    let mut labels = Vec::new();
    let mut rectangles = 0;
    let mut diamonds = 0;
    let mut triangles = 0;
    let mut directions = 0;
    for shape in shapes {
        match shape {
            Geometry::Rectangle { .. } => rectangles += 1,
            Geometry::Text { label } => {
                if let Some((positive, negative)) = input_heights {
                    match label.value.as_str() {
                        "X" => assert_eq!(label.at[1], positive, "{context} noninverting input"),
                        "Y" => assert_eq!(label.at[1], negative, "{context} inverting input"),
                        _ => {}
                    }
                }
                labels.push(label.value.as_str());
            }
            Geometry::Polyline { points } => {
                if let [a, _, _, _, end] = points.as_slice()
                    && a == end
                {
                    diamonds += 1;
                }
                if let [a, b, c, end] = points.as_slice()
                    && a == end
                {
                    triangles += 1;
                    let right =
                        [[a, b, c], [b, c, a], [c, a, b]]
                            .into_iter()
                            .any(|[top, tip, bottom]| {
                                top[0] == bottom[0]
                                    && tip[0] > top[0]
                                    && tip[1] == i32::midpoint(top[1], bottom[1])
                            });
                    if right {
                        directions += 1;
                    }
                }
            }
            _ => {}
        }
    }
    assert_eq!(rectangles, 1, "{context} rectangular body");
    let sinks = expected
        .pins
        .iter()
        .filter(|pin| pin.2 == "open_collector")
        .count();
    assert_eq!(diamonds, sinks, "{context} sink output marks");
    for label in expected.labels {
        assert!(labels.contains(label), "{context} lacks label {label}");
    }
    for label in expected.absent {
        assert!(!labels.contains(label), "{context} has label {label}");
    }
    let count = expected.triangles;
    assert_eq!(
        (triangles, directions),
        (count, count),
        "{context} closed triangles and right direction marks"
    );
}

#[test]
fn power_management_comparators() -> Result<(), String> {
    check_devices("kicad/Power_Management", "IEC 60617", DEVICES)
}

#[test]
fn cern_interface_comparators_and_drivers() -> Result<(), String> {
    check_devices(
        "cern/SchLib/Analog & Interface",
        "Alternate",
        interface::DEVICES,
    )
}

trait ExpectedUnit {
    fn check_standard(&self, _name: &str, _body: &Drawing, _context: &str) {}
    fn pins(&self) -> Result<Vec<Pin<'_>>, String>;
    fn check_iec(&self, name: &str, body: &Drawing, context: &str);
}

impl ExpectedUnit for Unit {
    fn pins(&self) -> Result<Vec<Pin<'_>>, String> {
        Ok(self.pins.to_vec())
    }
    fn check_iec(&self, name: &str, body: &Drawing, context: &str) {
        let shapes = body
            .artwork
            .graphics
            .iter()
            .map(|graphic| &graphic.geometry);
        check_shape(name, shapes, self, context);
    }
}

fn check_devices<U: ExpectedUnit>(
    library: &str,
    style_name: &str,
    devices: &[(&str, &[U])],
) -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../libraries/{library}.kicad_sym"));
    let mut reviewed = BTreeSet::new();
    for item in files::load(&path, None)? {
        let Some((name, units)) = devices.iter().find(|entry| entry.0 == item.name.as_str()) else {
            continue;
        };
        let Asset::Symbol(component) = &item.asset else {
            continue;
        };
        assert!(reviewed.insert(*name), "{name} appears twice");
        assert_eq!(component.body_styles, ["Standard", style_name], "{name}");
        let found: BTreeSet<_> = component.pins.iter().map(|pin| pin.unit).collect();
        assert_eq!(found.len(), units.len(), "{name} unit count");
        for (unit, expected) in (1..).zip(units.iter()) {
            let mut wanted = expected.pins()?;
            wanted.sort_unstable();
            let numbers: BTreeSet<_> = wanted.iter().map(|pin| pin.0).collect();
            assert_eq!(
                numbers.len(),
                wanted.len(),
                "{name} unit {unit} duplicate pad"
            );
            let mut endpoints = None;
            for style in [STANDARD, IEC] {
                let context = format!("{name} unit {unit} style {style}");
                let entry = placement(&item, unit, style)?;
                let mut editor = crate::Editor::default();
                let state = editor.place_model(&entry, Point::new(100, 100))?;
                let part = &state.parts[0];
                let body = library_symbol::embedded(part).ok_or("lost library drawing")?;
                assert_eq!(body.style, style, "{context}");
                let mut pins: Vec<_> = body
                    .pins
                    .iter()
                    .map(|p| (p.number.as_str(), p.name.as_str(), p.electrical.as_str()))
                    .collect();
                pins.sort_unstable();
                assert_eq!(pins, wanted, "{context} pins");
                let places: BTreeMap<_, _> = part
                    .pin_places()
                    .into_iter()
                    .map(|(number, at)| (number.to_owned(), at))
                    .collect();
                assert_eq!(places.len(), wanted.len(), "{context} pad count");
                let connected: BTreeSet<_> = places.keys().map(String::as_str).collect();
                assert_eq!(connected, numbers, "{context} placed pins");
                assert_eq!(
                    &places,
                    endpoints.get_or_insert_with(|| places.clone()),
                    "{context} positions"
                );
                if style == IEC {
                    expected.check_iec(name, body, &context);
                } else {
                    expected.check_standard(name, body, &context);
                }
                let nc = wanted.iter().filter(|pin| pin.2 == "no_connect").count();
                check_amplifier_wires(&fixture, &mut editor, part, &[], nc)?;
            }
        }
    }
    let wanted_names: BTreeSet<_> = devices.iter().map(|entry| entry.0).collect();
    assert_eq!(reviewed, wanted_names, "reviewed devices");
    Ok(())
}
