//! TIARA's IEC-style stock drawings for native sheets. Drawing units are
//! eighths of a grid square. The terminal spans come from the RLC, divider
//! and parallel stepping TSC examples, independently of the body outlines.

use super::{Figure, Pin, Place, Point, SymbolDrawing};
use crate::ddb_device::{Facing, UNITS_PER_SQUARE};
use crate::ddb_graphics::{Shape, ShapeMode};
use std::sync::LazyLock;

const SPAN: i16 = 5 * UNITS_PER_SQUARE;

const fn line(x: i16, y: i16, end_x: i16, end_y: i16) -> Figure {
    Figure::Line {
        from: Place { x, y },
        to: Place { x: end_x, y: end_y },
    }
}

const fn circle(x: i16, y: i16, radius: i16) -> Figure {
    Figure::Shape(Shape {
        mode: ShapeMode::Ellipse,
        from: Place {
            x: x - radius,
            y: y - radius,
        },
        to: Place {
            x: x + radius,
            y: y + radius,
        },
        stroke: [0; 3],
        fill: None,
        width: 0,
    })
}

fn path(points: &[(i16, i16)]) -> Figure {
    Figure::Polyline {
        points: points.iter().map(|&(x, y)| Place { x, y }).collect(),
    }
}

fn drawing(
    kind: &str,
    mut figures: Vec<Figure>,
    terminals: &[(&str, i16, i16, Facing)],
) -> SymbolDrawing {
    let pins = terminals
        .iter()
        .map(|&(name, x, y, facing)| {
            let at = Place { x, y };
            figures.push(Figure::Pin {
                name: name.into(),
                at,
                facing,
            });
            let (x, y) = at.in_squares();
            Pin::new(name, Point::new(x.into(), y.into())).facing(facing)
        })
        .collect();
    SymbolDrawing {
        designator: kind.into(),
        figures,
        pins,
    }
}

fn horizontal(kind: &str, body: Vec<Figure>, names: [&str; 2]) -> SymbolDrawing {
    drawing(
        kind,
        body,
        &[
            (names[0], 0, 0, Facing::Left),
            (names[1], SPAN, 0, Facing::Right),
        ],
    )
}

fn source(kind: &str) -> SymbolDrawing {
    let mut body = vec![
        line(0, 0, 10, 0),
        circle(20, 0, 10),
        line(30, 0, SPAN, 0),
        line(4, -7, 4, -3),
        line(2, -5, 6, -5),
        line(34, -5, 38, -5),
    ];
    if kind == "VS" {
        body.extend([
            line(14, -2, 26, -2),
            line(14, 2, 16, 2),
            line(19, 2, 21, 2),
            line(24, 2, 26, 2),
        ]);
    } else {
        body.push(path(&[
            (13, 0),
            (15, -3),
            (17, -4),
            (19, -2),
            (21, 2),
            (23, 4),
            (25, 3),
            (27, 0),
        ]));
        if kind == "IG" {
            // Class 0x0210 drives current from + to -. Its two contacts
            // span five grid squares, as in meters/divider.tsc.
            body.extend([line(12, 14, 28, 14), path(&[(23, 11), (28, 14), (23, 17)])]);
        }
    }
    horizontal(kind, body, ["+", "-"])
}

// Native class 0x020e drives from pin 1 to pin 2.
fn current_source() -> SymbolDrawing {
    horizontal(
        "IS",
        vec![
            line(0, 0, 10, 0),
            circle(20, 0, 10),
            line(30, 0, SPAN, 0),
            line(14, 0, 26, 0),
            path(&[(21, -4), (26, 0), (21, 4)]),
        ],
        ["1", "2"],
    )
}

fn macro_pin() -> SymbolDrawing {
    drawing(
        "MacroPin",
        vec![
            line(0, 0, 5, 0),
            path(&[(5, 0), (9, -4), (13, 0), (9, 4), (5, 0)]),
        ],
        &[("1", 0, 0, Facing::Left)],
    )
}

// The open tap in analog/tap.tsc spans the same five squares as a
// vertical voltmeter. The caption end is the positive terminal.
fn voltage_tap() -> SymbolDrawing {
    drawing(
        "VoltageTap",
        vec![
            line(0, 0, 0, 9),
            circle(0, 12, 3),
            line(0, SPAN - 9, 0, SPAN),
            circle(0, SPAN - 12, 3),
            line(-9, 12, -5, 12),
            line(-7, 10, -7, 14),
            line(-9, SPAN - 12, -5, SPAN - 12),
        ],
        &[("+", 0, 0, Facing::Up), ("-", 0, SPAN, Facing::Down)],
    )
}

// The upper terminal is the positive side of the recorded differential signal.
fn vertical_meter(kind: &str, mut body: Vec<Figure>) -> SymbolDrawing {
    body.extend([line(-7, 5, -3, 5), line(-5, 3, -5, 7), line(-7, 35, -3, 35)]);
    drawing(
        kind,
        body,
        &[("+", 0, 0, Facing::Up), ("-", 0, SPAN, Facing::Down)],
    )
}

fn speaker() -> SymbolDrawing {
    vertical_meter(
        "SP",
        vec![
            line(0, 0, 0, 12),
            path(&[(-5, 12), (5, 12), (5, 28), (-5, 28), (-5, 12)]),
            path(&[(5, 12), (16, 5), (16, 35), (5, 28)]),
            line(0, 28, 0, SPAN),
        ],
    )
}

// The unrotated v0x42 modulator and stereo circuits place the inputs
// three and five grid squares below the anchor. The output is at (8,4).
fn multiplier() -> SymbolDrawing {
    drawing(
        "Multiplier",
        vec![
            line(0, 24, 16, 24),
            line(0, 40, 16, 40),
            path(&[(16, 16), (48, 16), (48, 48), (16, 48), (16, 16)]),
            line(24, 24, 40, 40),
            line(24, 40, 40, 24),
            line(48, 32, 64, 32),
        ],
        &[
            ("1", 0, 24, Facing::Left),
            ("2", 0, 40, Facing::Left),
            ("3", 64, 32, Facing::Right),
        ],
    )
}

// The two positive inputs are interchangeable. The local left and bottom
// contacts feed the sum at the right contact in the unrotated v0x42 records.
fn adder() -> SymbolDrawing {
    drawing(
        "Adder",
        vec![
            line(0, 16, 6, 16),
            line(16, 26, 16, 32),
            circle(16, 16, 10),
            line(11, 16, 21, 16),
            line(16, 11, 16, 21),
            line(26, 16, 32, 16),
        ],
        &[
            ("1", 0, 16, Facing::Left),
            ("2", 16, 32, Facing::Down),
            ("3", 32, 16, Facing::Right),
        ],
    )
}

/// A fallback for a verified native class only. Numbered library devices
/// and user catalogue entries retain their own identities and pin mappings.
#[must_use]
pub fn native_fallback(tag: u16) -> Option<&'static SymbolDrawing> {
    static RESISTOR: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        horizontal(
            "R",
            vec![
                line(0, 0, 8, 0),
                path(&[(8, -5), (32, -5), (32, 5), (8, 5), (8, -5)]),
                line(32, 0, SPAN, 0),
            ],
            ["1", "2"],
        )
    });
    static CAPACITOR: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        horizontal(
            "C",
            vec![
                line(0, 0, 17, 0),
                line(17, -10, 17, 10),
                line(23, -10, 23, 10),
                line(23, 0, SPAN, 0),
            ],
            ["1", "2"],
        )
    });
    static INDUCTOR: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        let mut body = vec![line(0, 0, 4, 0), line(36, 0, SPAN, 0)];
        for x in [4, 12, 20, 28] {
            body.push(path(&[
                (x, 0),
                (x, -3),
                (x + 1, -5),
                (x + 2, -6),
                (x + 4, -7),
                (x + 6, -6),
                (x + 7, -5),
                (x + 8, -3),
                (x + 8, 0),
            ]));
        }
        horizontal("L", body, ["1", "2"])
    });
    static CURRENT: LazyLock<SymbolDrawing> = LazyLock::new(current_source);
    static DC: LazyLock<SymbolDrawing> = LazyLock::new(|| source("VS"));
    static GENERATOR: LazyLock<SymbolDrawing> = LazyLock::new(|| source("VG"));
    static CURRENT_GENERATOR: LazyLock<SymbolDrawing> = LazyLock::new(|| source("IG"));
    static GROUND: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "GND",
            vec![
                line(0, 0, 0, 6),
                line(-8, 6, 8, 6),
                line(-5, 9, 5, 9),
                line(-2, 12, 2, 12),
            ],
            &[("1", 0, 0, Facing::Up)],
        )
    });
    static OUTPUT: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "Output",
            vec![line(0, 0, 0, -5), circle(0, -8, 3)],
            &[("1", 0, 0, Facing::Down)],
        )
    });
    static METER: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        vertical_meter(
            "Voltmeter",
            vec![
                line(0, 0, 0, 10),
                circle(0, 20, 10),
                line(0, 30, 0, SPAN),
                path(&[(-5, 15), (0, 25), (5, 15)]),
            ],
        )
    });
    static MACRO_PIN: LazyLock<SymbolDrawing> = LazyLock::new(macro_pin);
    // A native jumper can sit directly on MAX/MIN or RCO without a wire.
    static TERMINAL: LazyLock<SymbolDrawing> =
        LazyLock::new(|| drawing("J", vec![circle(0, 0, 3)], &[("1", 0, 0, Facing::Left)]));
    static TAP: LazyLock<SymbolDrawing> = LazyLock::new(voltage_tap);
    static SPEAKER: LazyLock<SymbolDrawing> = LazyLock::new(speaker);
    if let Some(symbol) = arithmetic(tag).or_else(|| digital(tag)) {
        return Some(symbol);
    }
    Some(match crate::stock_components::kind_for_native_tag(tag)? {
        "R" => &RESISTOR,
        "C" => &CAPACITOR,
        "L" => &INDUCTOR,
        "VG" => &GENERATOR,
        "IG" => &CURRENT_GENERATOR,
        "VS" => &DC,
        "IS" => &CURRENT,
        "GND" => &GROUND,
        "Output" => &OUTPUT,
        "Terminal" => &TERMINAL,
        "MacroPin" => &MACRO_PIN,
        "Voltmeter" => &METER,
        "Speaker" => &SPEAKER,
        "VoltageTap" => &TAP,
        _ => return None,
    })
}

fn arithmetic(tag: u16) -> Option<&'static SymbolDrawing> {
    static MULTIPLIER: LazyLock<SymbolDrawing> = LazyLock::new(multiplier);
    static ADDER: LazyLock<SymbolDrawing> = LazyLock::new(adder);
    match tag {
        crate::schematic_file::multiplier::TAG => Some(&MULTIPLIER),
        crate::schematic_file::adder::TAG => Some(&ADDER),
        _ => None,
    }
}

// The two-input native gates share pin geometry. Draw IEC function marks
// separately from the external library, including the three lead strokes.
fn gate(mark: &str) -> SymbolDrawing {
    drawing(
        "U",
        vec![
            path(&[(8, 0), (40, 0), (40, 32), (8, 32), (8, 0)]),
            line(0, 8, 8, 8),
            line(0, 24, 8, 24),
            line(40, 16, 48, 16),
            Figure::Text(crate::ddb_graphics::Text::owned(
                mark.into(),
                Place { x: 16, y: 8 },
            )),
        ],
        &[
            ("0", 0, 8, Facing::Left),
            ("1", 0, 24, Facing::Left),
            ("2", 48, 16, Facing::Right),
        ],
    )
}

// The single contact lies at the native origin. The slashed lead and
// display frame are TIARA's own drawing for an aggregate probe.
static BUS_OUTPUT: LazyLock<SymbolDrawing> = LazyLock::new(|| {
    drawing(
        "Q",
        vec![
            line(0, 0, 12, 0),
            line(3, 5, 9, -5),
            path(&[(12, -9), (44, -9), (44, 9), (12, 9), (12, -9)]),
            path(&[(19, -4), (16, -4), (16, 4), (19, 4)]),
            line(23, 3, 23, 4),
            line(28, 3, 28, 4),
            line(33, 3, 33, 4),
            path(&[(37, -4), (40, -4), (40, 4), (37, 4)]),
        ],
        &[("1", 0, 0, Facing::Left)],
    )
});
static PULSE: LazyLock<SymbolDrawing> = LazyLock::new(|| {
    drawing(
        "PSG",
        vec![
            path(&[(-36, -10), (-12, -10), (-12, 10), (-36, 10), (-36, -10)]),
            path(&[(-32, 4), (-28, 4), (-28, -4), (-20, -4), (-20, 4), (-16, 4)]),
            line(-12, 0, 0, 0),
        ],
        &[("1", 0, 0, Facing::Right)],
    )
});

// Two-terminal sources drive pin 2 at the origin. Pin 1 meets the return
// five squares below, independently of the caption and signal polarity.
fn digital_source(clock: bool) -> SymbolDrawing {
    let waveform = if clock {
        path(&[
            (-8, 24),
            (-6, 24),
            (-6, 16),
            (-1, 16),
            (-1, 24),
            (4, 24),
            (4, 16),
            (8, 16),
        ])
    } else {
        path(&[(-8, 24), (-4, 24), (-4, 16), (4, 16), (4, 24), (8, 24)])
    };
    drawing(
        if clock { "CLK" } else { "PSG" },
        vec![
            line(0, 0, 0, 8),
            circle(0, 20, 12),
            waveform,
            line(0, 32, 0, 40),
        ],
        &[("1", 0, 40, Facing::Down), ("2", 0, 0, Facing::Up)],
    )
}

// Original TIARA drawing. Package numbers are electrical identities, not
// the order of the pins on the drawing. The TTL supplies are implicit.
fn decade_counter() -> SymbolDrawing {
    use crate::ddb_graphics::Text;
    let mut figures = vec![
        path(&[(0, 0), (80, 0), (80, 144), (0, 144), (0, 0)]),
        path(&[(0, 43), (6, 48), (0, 53)]),
        Figure::Text(Text::owned("74190".into(), Place { x: 41, y: 121 })),
    ];
    let mut pins = Vec::new();
    for (number, name, y) in [
        ("4", "CTEN", 16),
        ("5", "D/U", 32),
        ("14", "CLK", 48),
        ("11", "LOAD", 64),
        ("15", "A", 80),
        ("1", "B", 96),
        ("10", "C", 112),
        ("9", "D", 128),
    ] {
        if matches!(number, "4" | "11") {
            figures.extend([line(-8, y, -6, y), circle(-3, y, 3)]);
        } else {
            figures.push(line(-8, y, 0, y));
        }
        figures.push(Figure::Text(Text::owned(
            name.into(),
            Place { x: 10, y: y - 5 },
        )));
        pins.push((number, -8, y, Facing::Left));
    }
    for (number, name, y) in [
        ("12", "MAX/MIN", 16),
        ("13", "RCO", 32),
        ("3", "QA", 48),
        ("2", "QB", 64),
        ("6", "QC", 80),
        ("7", "QD", 96),
    ] {
        if number == "13" {
            figures.extend([circle(83, y, 3), line(86, y, 88, y)]);
        } else {
            figures.push(line(80, y, 88, y));
        }
        let x = match number {
            "12" => 39,
            "13" => 56,
            _ => 61,
        };
        figures.push(Figure::Text(Text::owned(
            name.into(),
            Place { x, y: y - 5 },
        )));
        pins.push((number, 88, y, Facing::Right));
    }
    drawing("U", figures, &pins)
}

fn digital(tag: u16) -> Option<&'static SymbolDrawing> {
    use crate::schematic_file::digital;
    static COUNTER: LazyLock<SymbolDrawing> = LazyLock::new(decade_counter);
    static PULSE_PAIR: LazyLock<SymbolDrawing> = LazyLock::new(|| digital_source(false));
    static CLOCK_PAIR: LazyLock<SymbolDrawing> = LazyLock::new(|| digital_source(true));
    static INVERTER: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "U",
            vec![
                line(0, 0, 8, 0),
                path(&[(8, -12), (28, -12), (28, 12), (8, 12), (8, -12)]),
                Figure::Text(crate::ddb_graphics::Text::owned(
                    "1".into(),
                    Place { x: 14, y: -8 },
                )),
                circle(31, 0, 3),
                line(34, 0, 40, 0),
            ],
            &[("0", 0, 0, Facing::Left), ("1", 40, 0, Facing::Right)],
        )
    });
    static AND: LazyLock<SymbolDrawing> = LazyLock::new(|| gate("&"));
    static OR: LazyLock<SymbolDrawing> = LazyLock::new(|| gate("≥1"));
    static XOR: LazyLock<SymbolDrawing> = LazyLock::new(|| gate("=1"));
    static BOARD_PIN: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "P",
            vec![
                line(0, 0, 0, -6),
                path(&[(-5, -6), (5, -6), (5, -16), (-5, -16), (-5, -6)]),
            ],
            &[("1", 0, 0, Facing::Down)],
        )
    });
    static LOW: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "U",
            vec![
                path(&[(-8, -8), (8, -8), (8, 8), (-8, 8), (-8, -8)]),
                path(&[(-3, -5), (3, -5), (3, 5), (-3, 5), (-3, -5)]),
                line(8, 0, 16, 0),
            ],
            &[("1", 16, 0, Facing::Right)],
        )
    });
    static SWITCH: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "S",
            vec![
                path(&[(0, 0), (36, 0), (36, 16), (0, 16), (0, 0)]),
                line(36, 8, 48, 8),
                path(&[(5, 11), (14, 11), (14, 5), (30, 5)]),
            ],
            &[("3", 48, 8, Facing::Right)],
        )
    });
    static PROBE: LazyLock<SymbolDrawing> = LazyLock::new(|| {
        drawing(
            "P",
            vec![
                line(0, 0, 0, -6),
                circle(0, -14, 8),
                path(&[(-5, -11), (-1, -11), (-1, -17), (5, -17)]),
            ],
            &[("1", 0, 0, Facing::Down)],
        )
    });
    Some(match tag {
        digital::INVERTER => &INVERTER,
        digital::AND => &AND,
        digital::OR => &OR,
        digital::XOR => &XOR,
        digital::FPGA_PIN => &BOARD_PIN,
        digital::BUS_OUTPUT => &BUS_OUTPUT,
        digital::SN74190 => &COUNTER,
        digital::PULSE => &PULSE_PAIR,
        digital::CLOCK => &CLOCK_PAIR,
        digital::SINGLE_PULSE => &PULSE,
        digital::DIGITAL_LOW => &LOW,
        digital::HIGH_LOW_SWITCH => &SWITCH,
        digital::LOGIC_INDICATOR_2 => &PROBE,
        _ => return None,
    })
}
