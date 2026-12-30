//! CERN and `KiCad` line drivers, receivers and bus buffers in both drawing styles.

mod cern;
mod differential;
mod kicad;
mod uart;

use super::{Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

/// Pad number, label and electrical type.
type Pin = (&'static str, &'static str, &'static str);

struct Case {
    model: &'static str,
    /// `pad:label:kind`, with i input, o output, b bidirectional, w supply, v reference output and p passive.
    pins: &'static [&'static str],
    inverted: &'static str,
    tri_state: &'static str,
    nc: &'static str,
    /// Signal pads of each unit, or empty for a single unit with visible rails.
    units: &'static [&'static str],
}

const DRIVER: &str = "1:1A:i 7:2A:i 9:3A:i 15:4A:i 4:G:i 12:~{G}:i 2:1Y:o 3:1Z:o 6:2Y:o 5:2Z:o 10:3Y:o 11:3Z:o 14:4Y:o 13:4Z:o 16:VCC:w 8:GND:w";
const RECEIVER: &str = "2:1A:i 1:1B:i 6:2A:i 7:2B:i 10:3A:i 9:3B:i 14:4A:i 15:4B:i 4:G:i 12:~{G}:i 3:1Y:o 5:2Y:o 11:3Y:o 13:4Y:o 16:VCC:w 8:GND:w";
const LVDS: &str = "2:DIN1:i 3:DIN2:i 6:DIN3:i 7:DIN4:i 1:EN:i 8:~{EN}:i 4:VCC:w 15:DOUT1+:o 16:DOUT1-:o 14:DOUT2+:o 13:DOUT2-:o 11:DOUT3+:o 12:DOUT3-:o 10:DOUT4+:o 9:DOUT4-:o 5:GND:w";
const BUFFER: &str = "20:VCC:w 10:GND:w 1:~{OE}:i 2:A0:i 4:A1:i 6:A2:i 8:A3:i 18:Y0:o 16:Y1:o 14:Y2:o 12:Y3:o 19:~{OE}:i 17:A0:i 15:A1:i 13:A2:i 11:A3:i 3:Y0:o 5:Y1:o 7:Y2:o 9:Y3:o";

const ONE_BASED: &str = "20:VCC:w 10:GND:w 1:~{OE}:i 2:A1:i 4:A2:i 6:A3:i 8:A4:i 18:Y1:o 16:Y2:o 14:Y3:o 12:Y4:o 19:~{OE}:i 11:A1:i 13:A2:i 15:A3:i 17:A4:i 9:Y1:o 7:Y2:o 5:Y3:o 3:Y4:o";

const DRIVER_INVERTED: &str = "3 5 11 13 12";
const DRIVER_OUTPUTS: &str = "2 3 6 5 10 11 14 13";
const RECEIVER_INVERTED: &str = "1 7 9 15 12";
const RECEIVER_OUTPUTS: &str = "3 5 11 13";
const LVDS_INVERTED: &str = "16 13 12 9 8";
const LVDS_OUTPUTS: &str = "15 16 14 13 11 12 10 9";
const BUFFER_OUTPUTS: &str = "18 16 14 12 3 5 7 9";
const BUFFER_UNITS: &[&str] = &["1 2 4 6 8 18 16 14 12", "19 17 15 13 11 3 5 7 9"];

const INTERFACE: &[Case] = &[
    Case {
        model: "AM26C31",
        pins: &[DRIVER],
        inverted: DRIVER_INVERTED,
        tri_state: DRIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26C32",
        pins: &[RECEIVER],
        inverted: RECEIVER_INVERTED,
        tri_state: RECEIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LV31",
        pins: &[DRIVER],
        inverted: DRIVER_INVERTED,
        tri_state: DRIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LV31EIRGY",
        pins: &[DRIVER, "17:EP:p"],
        inverted: DRIVER_INVERTED,
        tri_state: DRIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LV32",
        pins: &[RECEIVER],
        inverted: RECEIVER_INVERTED,
        tri_state: RECEIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    // TI numbers channel B at pads 14, 15 and 13, and channel C at 6, 7 and 5.
    Case {
        model: "DS26C32ATM",
        pins: &[
            "2:+INA:i 1:-INA:i 14:+INB:i 15:-INB:i 6:+INC:i 7:-INC:i 10:+IND:i 9:-IND:i",
            "4:EN:i 12:~{EN}:i 3:OUTA:o 13:OUTB:o 5:OUTC:o 11:OUTD:o 16:VCC:w 8:GND:w",
        ],
        inverted: "1 15 7 9 12",
        tri_state: "3 13 5 11",
        nc: "",
        units: &[],
    },
    Case {
        model: "DS26LS31C",
        pins: &[
            "1:INA:i 7:INB:i 9:INC:i 15:IND:i 4:EN:i 12:~{EN}:i 16:VCC:w 8:GND:w",
            "2:OA+:o 3:OA-:o 6:OB+:o 5:OB-:o 10:OC+:o 11:OC-:o 14:OD+:o 13:OD-:o",
        ],
        inverted: DRIVER_INVERTED,
        tri_state: DRIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "DS26LV32AT",
        pins: &[
            "2:RI1+:i 1:RI1-:i 6:RI2+:i 7:RI2-:i 10:RI3+:i 9:RI3-:i 14:RI4+:i 15:RI4-:i",
            "4:EN:i 12:~{EN}:i 3:RO1:o 5:RO2:o 11:RO3:o 13:RO4:o 16:VCC:w 8:GND:w",
        ],
        inverted: RECEIVER_INVERTED,
        tri_state: RECEIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "DS89C21TM",
        pins: &["2:RO:o 3:DI:i 1:VCC:w 8:RI:i 7:~{RI}:i 6:DO:o 5:~{DO}:o 4:GND:w"],
        inverted: "7 5",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "DS90LV047A",
        pins: &[LVDS],
        inverted: LVDS_INVERTED,
        tri_state: LVDS_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LVDS047",
        pins: &[LVDS],
        inverted: LVDS_INVERTED,
        tri_state: LVDS_OUTPUTS,
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LVDM31",
        pins: &[DRIVER],
        inverted: DRIVER_INVERTED,
        tri_state: DRIVER_OUTPUTS,
        nc: "",
        units: &[],
    },
];

const LOGIC: &[Case] = &[
    Case {
        model: "74140",
        pins: &[
            "14:VCC:w 7:GND:w 1:A:i 2:B:i 4:C:i 5:D:i 6:Y:o",
            "9:A:i 10:B:i 12:C:i 13:D:i 8:Y:o",
        ],
        inverted: "6 8",
        tri_state: "",
        nc: "3 11",
        units: &["1 2 4 5 6", "9 10 12 13 8"],
    },
    Case {
        model: "75183",
        pins: &[
            "14:VCC:w 7:GND:w 1:A:i 2:B:i 3:C:i 4:D:i 5:Y:o 6:Z:o",
            "10:A:i 11:B:i 12:C:i 13:D:i 9:Y:o 8:Z:o",
        ],
        inverted: "6 8",
        tri_state: "",
        nc: "",
        units: &["1 2 3 4 5 6", "10 11 12 13 9 8"],
    },
    Case {
        model: "74240",
        pins: &[BUFFER],
        inverted: "1 19 18 16 14 12 3 5 7 9",
        tri_state: BUFFER_OUTPUTS,
        nc: "",
        units: BUFFER_UNITS,
    },
    Case {
        model: "74244",
        pins: &[BUFFER],
        inverted: "1 19",
        tri_state: BUFFER_OUTPUTS,
        nc: "",
        units: BUFFER_UNITS,
    },
    Case {
        model: "74240_a",
        pins: &[ONE_BASED],
        inverted: "1 19 18 16 14 12 3 5 7 9",
        tri_state: BUFFER_OUTPUTS,
        nc: "",
        units: BUFFER_UNITS,
    },
    Case {
        model: "74244_a",
        pins: &[ONE_BASED],
        inverted: "1 19",
        tri_state: BUFFER_OUTPUTS,
        nc: "",
        units: BUFFER_UNITS,
    },
];

// CERN and `KiCad` can use different symbol origins for the same package.
fn horizontal_center(body: &Drawing) -> i32 {
    body.artwork
        .graphics
        .iter()
        .find_map(|g| match &g.geometry {
            Geometry::Rectangle { start, end } => Some(i32::midpoint(start[0], end[0])),
            _ => None,
        })
        .unwrap_or_default()
}

fn check_iec(body: &Drawing, model: &str, unit: u16) {
    // Half-duplex CERN layouts put the receiver qualifier left of the
    // bus compartment. Older single-direction banks use the origin.
    let center = if differential::includes(model) {
        horizontal_center(body)
    } else {
        0
    };
    let mut boxes = 0;
    let mut hysteresis = 0;
    let mut markers = Vec::new();
    let mut labels = Vec::new();
    for g in &body.artwork.graphics {
        match &g.geometry {
            Geometry::Rectangle { .. } => boxes += 1,
            Geometry::Text { label } => labels.push(label.value.as_str()),
            Geometry::Polyline { points } => {
                // Each hysteresis loop has one rising step and a shorter return.
                if let [a, b, c, d] = points.as_slice()
                    && a[0] < b[0]
                    && b[0] == c[0]
                    && c[0] < d[0]
                    && a[1] == b[1]
                    && b[1] < c[1]
                    && c[1] == d[1]
                {
                    let x = i32::midpoint(a[0], b[0]);
                    let back = [[x, a[1]], [x, c[1]], *c];
                    assert!(body.artwork.graphics.iter().any(|other| matches!(
                        &other.geometry, Geometry::Polyline { points } if points.as_slice() == back
                    )), "{model} unit {unit} missing hysteresis return");
                    hysteresis += 1;
                }
                if let [a, b, c, d] = points.as_slice()
                    && a == d
                    && a[1] == b[1]
                    && c[1] < a[1]
                {
                    assert_eq!(a[0] + b[0], 2 * c[0], "{model} unit {unit}");
                    assert!(g.stroke.width_nm > 0 && c[0] != center && a[0] != b[0]);
                    markers.push(((c[0] - center).signum(), i32::midpoint(a[1], c[1])));
                }
            }
            other => panic!("unexpected {model} graphic {other:?}"),
        }
    }
    let loops = match model {
        _ if differential::includes(model) => usize::from(model != "SN65LVDM176"),
        _ if uart::is_bus_transceiver(model) => 1,
        "DS89C21TM" | "75LBC179" => 1,
        "74365" => 6,
        "74HC7541D" => 8,
        "LTC1519" if unit <= 2 => 2,
        "AM26C32" | "AM26LV32" | "DS26C32ATM" | "DS26LV32AT" | "AM26LV32xD" | "AM26LV32xNS"
        | "LTC1518" | "TB5R1D" | "TB5R1DW" => 4,
        _ => 0,
    };
    assert_eq!(hysteresis, loops, "{model} unit {unit} receiver hysteresis");
    assert_eq!(boxes, 1, "{model} unit {unit}");
    let mut outputs: Vec<_> = body
        .pins
        .iter()
        .filter(|p| matches!(p.electrical.as_str(), "tri_state" | "bidirectional"))
        .map(|p| ((p.position_nm[0] - center).signum(), p.position_nm[1]))
        .collect();
    markers.sort_unstable();
    outputs.sort_unstable();
    assert_eq!(
        markers, outputs,
        "{model} unit {unit} high impedance outputs"
    );
    assert_eq!(
        labels.contains(&"110 Ω"),
        model.starts_with("SN65LVDT2"),
        "{model} termination"
    );
    assert_eq!(
        labels.iter().filter(|x| **x == "−125 mV").count(),
        if model.starts_with("TB5R2") { 4 } else { 0 },
        "{model} receiver threshold"
    );
    let gate = match model {
        _ if uart::is_bus_transceiver(model) || differential::includes(model) => None,
        "74140" | "75183" | "DS90LV047A" | "SN65LVDS047" | "SN65LVDS047D" | "SN65LVDS047PW"
        | "74365" | "74540" | "74540_EP" | "74541" | "74541_EP" | "74541_a" | "74HC7541D" => {
            Some("&")
        }
        "74240" | "74244" | "74240_a" | "74244_a" | "DS89C21TM" | "LTC1519" | "LTC1689"
        | "DS90C402" | "DS90LV011A" | "DS90LV027A" | "FIN1019M" | "FIN1019MTC" | "SN65LVDS1D"
        | "SN65LVDS1DBV" | "SN65LVDS2D" | "SN65LVDS2DBV" | "SN65LVDT2D" | "SN65LVDT2DBV"
        | "100EL17" | "100EP16" | "10EP16" | "100EP16VA" | "74162244" | "742244ABQ"
        | "75LBC179" => None,
        _ => Some("≥1"),
    };
    assert_eq!(
        labels
            .iter()
            .copied()
            .filter(|s| matches!(*s, "&" | "≥1"))
            .collect::<Vec<_>>(),
        gate.into_iter().collect::<Vec<_>>(),
        "{model} control logic"
    );
}

fn has(list: &str, pad: &str) -> bool {
    list.split_whitespace().any(|number| number == pad)
}

fn expected_pins(case: &Case) -> Result<Vec<Pin>, String> {
    let mut pins = Vec::new();
    for entry in case.pins.iter().flat_map(|group| group.split_whitespace()) {
        let mut fields = entry.split(':');
        let (Some(pad), Some(name), Some(kind)) = (fields.next(), fields.next(), fields.next())
        else {
            return Err(entry.into());
        };
        let role = match kind {
            "i" => "input",
            "o" if has(case.tri_state, pad) => "tri_state",
            "o" => "output",
            "w" => "power_in",
            "b" => "bidirectional",
            "p" => "passive",
            "v" => "power_out",
            _ => return Err(entry.into()),
        };
        pins.push((pad, name, role));
    }
    pins.extend(
        case.nc
            .split_whitespace()
            .map(|pad| (pad, "NC", "no_connect")),
    );
    Ok(pins)
}

fn check_library(
    folder: &str,
    library: &str,
    cases: &[Case],
    hidden_rails: bool,
) -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("line.tsm");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries")
        .join(folder)
        .join(format!("{library}.kicad_sym"));
    let items = files::load(&path, None)?;
    for case in cases {
        let model = case.model;
        let item = items.iter().find(|p| p.name == model).ok_or(model)?;
        let super::Asset::Symbol(symbol) = &item.asset else {
            return Err(model.into());
        };

        uart::check_package(model, symbol);
        let expected = expected_pins(case)?;
        let hidden = expected
            .iter()
            .filter(|pin| pin.2 == "no_connect" || (hidden_rails && pin.2 == "power_in"))
            .map(|pin| pin.0)
            .collect::<Vec<_>>();
        for style in [1, 2] {
            let pins = symbol
                .pins
                .iter()
                .filter(|p| p.style == 0 || p.style == style)
                .collect::<Vec<_>>();
            assert_eq!(pins.len(), expected.len(), "{model}");
            for &(pad, name, role) in &expected {
                let p = pins.iter().find(|p| p.number == pad).ok_or(model)?;
                assert_eq!(p.name, name, "{model} pad {pad}");
                assert_eq!(p.electrical, role, "{model} pad {pad}");
                assert_eq!(p.hidden, hidden.contains(&pad), "{model} pad {pad}");
                // Most standard drawings use overbars or graphical inversions.
                let inverted = if style == 2 {
                    has(case.inverted, pad)
                } else {
                    matches!(model, "74140" | "75183") && matches!(pad, "6" | "8")
                };
                assert_eq!(
                    p.shape,
                    if inverted { "inverted" } else { "line" },
                    "{model} pad {pad}"
                );
            }
        }
        let units = u16::try_from(case.units.len().max(1)).map_err(|e| e.to_string())?;
        for unit in 1..=units {
            let selected = case.units.get(usize::from(unit - 1));
            let mut wanted = expected
                .iter()
                .map(|pin| pin.0)
                .filter(|pad| !hidden.contains(pad))
                .filter(|pad| selected.is_none_or(|list| has(list, pad)))
                .collect::<Vec<_>>();
            wanted.sort_unstable();
            let mut original = None;
            for style in [1, 2] {
                let mut editor = crate::Editor::default();
                let state =
                    editor.place_model(&placement(item, unit, style)?, Point::new(80, 80))?;
                editor.save(&saved)?;
                let restored = crate::Editor::default().open(&saved)?;
                assert_eq!(restored.parts, state.parts, "{model} unit {unit}");
                let part = &restored.parts[0];
                let body = library_symbol::embedded(part).ok_or(model)?;
                if style == 2 {
                    check_iec(body, model, unit);
                    cern::check_banks(body, model);
                    uart::check_direction(body, model);
                } else if model == "75LBC179" {
                    cern::check_polarity(body);
                }
                assert_eq!(body.style, style, "{model} unit {unit}");
                let supplies = if hidden_rails { 2 } else { 0 };
                assert_eq!(body.supplies.len(), supplies, "{model} unit {unit}");
                let mut pads = part
                    .pin_places()
                    .into_iter()
                    .map(|(n, at)| (n.to_owned(), at))
                    .collect::<Vec<_>>();
                pads.sort_by(|a, b| a.0.cmp(&b.0));
                let visible = pads
                    .iter()
                    .filter(|(n, _)| !hidden.contains(&n.as_str()))
                    .collect::<Vec<_>>();
                let numbers = visible.iter().map(|p| p.0.as_str()).collect::<Vec<_>>();
                assert_eq!(numbers, wanted, "{model} unit {unit}");
                // Every pad, the exposed one included, needs its own wire contact.
                assert!(
                    visible
                        .iter()
                        .enumerate()
                        .all(|(i, p)| visible[..i].iter().all(|other| other.1 != p.1)),
                    "{model} unit {unit} contacts overlap"
                );
                assert_eq!(original.get_or_insert_with(|| pads.clone()), &pads);
            }
        }
    }
    Ok(())
}

#[test]
fn cern_interface_line_packages() -> Result<(), String> {
    check_library("cern/SchLib", "Analog & Interface", INTERFACE, false)
}

#[test]
fn cern_logic_line_packages() -> Result<(), String> {
    check_library("cern/SchLib", "Standard Logic", LOGIC, true)
}
