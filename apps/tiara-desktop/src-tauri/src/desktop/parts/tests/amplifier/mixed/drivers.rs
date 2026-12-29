//! Exact contacts, rows, polarity and markers of three CERN interface packages.
//!
//! Expected coordinates are in micrometres, in the library's own axes: rows
//! below the origin are negative. `nm` is the only conversion to drawing units.

use super::{Drawing, ExpectedUnit, Geometry, Pin, check_devices};

type Spot = [i32; 2];
type Line = Vec<Spot>;
/// Pad number, name, electrical role and connection point.
type Contact = (&'static str, &'static str, &'static str, Spot);

const LIBRARY: &str = "cern/SchLib/Analog & Interface";
const STYLE: &str = "Alternate";

const DRIVER_ROWS: [i32; 4] = [-10_160, -12_700, -15_240, -17_780];
const INVERTER_ROWS: [i32; 2] = [-7_620, -15_240];
const BALANCED_ROWS: [i32; 2] = [-7_620, -10_160];

/// Drawn wedge that would repeat the inversion at an `MC3488A` output.
const OUTPUT_WEDGE: &[Spot] = &[[15_240, 0], [16_390, 0], [15_240, 670], [15_240, 0]];

const L6374FP: &[Contact] = &[
    ("12", "3ST/PP", "input", [-5_080, -2_540]),
    ("13", "C3", "passive", [-5_080, -5_080]),
    ("7", "I1", "input", [-5_080, -10_160]),
    ("8", "I2", "input", [-5_080, -12_700]),
    ("9", "I3", "input", [-5_080, -15_240]),
    ("10", "I4", "input", [-5_080, -17_780]),
    ("1", "VS", "power_in", [-5_080, -22_860]),
    ("2", "VCP", "power_out", [-5_080, -25_400]),
    ("19", "VPUMP", "input", [-5_080, -27_940]),
    ("20", "VC", "output", [-5_080, -30_480]),
    ("11", "REF", "input", [27_940, -2_540]),
    ("14", "DIAG", "open_collector", [27_940, -5_080]),
    ("4", "O1", "tri_state", [27_940, -10_160]),
    ("3", "O2", "tri_state", [27_940, -12_700]),
    ("18", "O3", "tri_state", [27_940, -15_240]),
    ("17", "O4", "tri_state", [27_940, -17_780]),
    ("5", "GND", "power_in", [27_940, -22_860]),
    ("6", "GND", "power_in", [27_940, -25_400]),
    ("15", "GND", "power_in", [27_940, -27_940]),
    ("16", "GND", "power_in", [27_940, -30_480]),
];

const MC3488A: &[Contact] = &[
    ("1", "WAVE", "passive", [-5_080, -2_540]),
    ("2", "INA", "input", [-5_080, -7_620]),
    ("3", "INB", "input", [-5_080, -15_240]),
    ("8", "VCC", "power_in", [-5_080, -20_320]),
    ("4", "GND", "power_in", [-5_080, -22_860]),
    ("7", "OUTA", "output", [20_320, -7_620]),
    ("6", "OUTB", "output", [20_320, -15_240]),
    ("5", "VEE", "power_in", [20_320, -22_860]),
];

const DRV135UA: &[Contact] = &[
    ("4", "VIN", "input", [-5_080, -2_540]),
    ("7", "+SENSE", "input", [-5_080, -7_620]),
    ("2", "-SENSE", "input", [-5_080, -10_160]),
    ("6", "V+", "power_in", [-5_080, -15_240]),
    ("5", "V-", "power_in", [-5_080, -17_780]),
    ("8", "+VO", "output", [25_400, -7_620]),
    ("1", "-VO", "output", [25_400, -10_160]),
    ("3", "GND", "power_in", [25_400, -17_780]),
];

struct Package {
    contacts: &'static [Contact],
    lines: Vec<Line>,
}

impl Package {
    /// Both views must put the same role at the same connection point.
    fn check_contacts(&self, body: &Drawing, context: &str) {
        let found = sorted(body.pins.iter().map(|pin| {
            (
                pin.number.as_str(),
                pin.name.as_str(),
                pin.electrical.as_str(),
                pin.position_nm,
            )
        }));
        let wanted = sorted(
            self.contacts
                .iter()
                .map(|&(number, name, role, at)| (number, name, role, nm(at))),
        );
        assert_eq!(found, wanted, "{context} contacts");
    }
}

impl ExpectedUnit for Package {
    fn pins(&self) -> Result<Vec<Pin<'_>>, String> {
        Ok(self
            .contacts
            .iter()
            .map(|&(number, name, role, _)| (number, name, role))
            .collect())
    }

    fn check_standard(&self, name: &str, body: &Drawing, context: &str) {
        self.check_contacts(body, context);
        assert!(
            body.pins.iter().all(|pin| pin.shape == "line"),
            "{context} default pin shapes"
        );
        if name == "MC3488A" {
            check_bubbles(body, context);
        }
    }

    fn check_iec(&self, name: &str, body: &Drawing, context: &str) {
        self.check_contacts(body, context);
        check_shapes(name, body, context);
        assert_eq!(
            sorted(polylines(body)),
            sorted(self.lines.iter().cloned()),
            "{context} polylines"
        );
        assert_eq!(rectangles(body), 1, "{context} body outline");
        match name {
            "L6374FP" => check_comparators(body, context),
            "MC3488A" => assert!(
                circles(body).is_empty(),
                "{context} pin shapes already show the inversion"
            ),
            _ => assert!(
                labels(body).iter().any(|(text, _)| text == "50Ω"),
                "{context} resistor value"
            ),
        }
    }
}

/// Active-low marks are native pin shapes; every other pin is a plain line.
fn check_shapes(name: &str, body: &Drawing, context: &str) {
    for pin in &body.pins {
        let wanted = match (name, pin.number.as_str()) {
            ("L6374FP", "12") => "input_low",
            ("MC3488A", "6" | "7") => "output_low",
            _ => "line",
        };
        assert_eq!(pin.shape, wanted, "{context} pin {} shape", pin.number);
    }
}

const fn nm([x, y]: Spot) -> Spot {
    [x * 1_000, y * 1_000]
}

/// Converts a shape drawn around row zero to its place on `row`.
fn on_row(row: i32, points: &[Spot]) -> Line {
    points.iter().map(|&[x, y]| nm([x, row + y])).collect()
}

fn sorted<T: Ord>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut items: Vec<_> = items.into_iter().collect();
    items.sort_unstable();
    items
}

fn polylines(body: &Drawing) -> Vec<Line> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            if let Geometry::Polyline { points } = &graphic.geometry {
                Some(points.clone())
            } else {
                None
            }
        })
        .collect()
}

fn circles(body: &Drawing) -> Vec<Spot> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            if let Geometry::Circle { center, .. } = &graphic.geometry {
                Some(*center)
            } else {
                None
            }
        })
        .collect()
}

fn rectangles(body: &Drawing) -> usize {
    body.artwork
        .graphics
        .iter()
        .filter(|graphic| matches!(&graphic.geometry, Geometry::Rectangle { .. }))
        .count()
}

/// Label texts without whitespace, with their positions.
fn labels(body: &Drawing) -> Vec<(String, Spot)> {
    body.artwork
        .graphics
        .iter()
        .filter_map(|graphic| {
            if let Geometry::Text { label } = &graphic.geometry {
                Some((label.value.split_whitespace().collect(), label.at))
            } else {
                None
            }
        })
        .collect()
}

fn check_bubbles(body: &Drawing, context: &str) {
    let bubbles = circles(body);
    assert_eq!(
        sorted(bubbles),
        sorted(INVERTER_ROWS.map(|row| nm([10_668, row]))),
        "{context} bubbles at output tips"
    );
    let drawn = polylines(body);
    for row in INVERTER_ROWS {
        assert!(
            !drawn.contains(&on_row(row, OUTPUT_WEDGE)),
            "{context} has both a bubble and a wedge"
        );
    }
}

fn check_comparators(body: &Drawing, context: &str) {
    let found = labels(body);
    let rows = found
        .iter()
        .filter(|(text, _)| text == "X>Y")
        .map(|(_, at)| at[1]);
    assert_eq!(
        sorted(rows),
        sorted(DRIVER_ROWS.map(|row| row * 1_000)),
        "{context} comparator rows"
    );
    assert!(
        found.iter().any(|(text, _)| text == "UCOMP"),
        "{context} comparator threshold"
    );
    for (value, row) in [("EN1", -2_540), ("1.25Vint.", -5_080), ("Y", -2_540)] {
        assert!(
            found
                .iter()
                .any(|(s, at)| s == value && at[1] == row * 1_000),
            "{context} missing {value}"
        );
    }
    let groups = found.iter().filter(|(s, _)| s == "1").map(|(_, at)| at[1]);
    assert_eq!(
        sorted(groups),
        sorted(DRIVER_ROWS.map(|row| row * 1_000)),
        "{context} enable rows"
    );
}

fn industrial_driver() -> Package {
    let mut lines = vec![
        on_row(-7_620, &[[0, 0], [22_860, 0]]),
        on_row(-20_320, &[[0, 0], [22_860, 0]]),
        // DIAG sinks current: a diamond with a bar along its lower corner.
        on_row(
            -5_080,
            &[
                [20_850, 0],
                [21_440, 590],
                [22_030, 0],
                [21_440, -590],
                [20_850, 0],
            ],
        ),
        on_row(-5_080, &[[20_700, -590], [22_180, -590]]),
    ];
    for row in DRIVER_ROWS {
        lines.extend([
            // The two strokes of the hysteresis mark.
            on_row(
                row,
                &[[10_960, -650], [12_400, -650], [12_400, 650], [13_120, 650]],
            ),
            on_row(row, &[[11_680, -650], [11_680, 650], [12_400, 650]]),
            // Signal direction, pointing right.
            on_row(
                row,
                &[[14_300, 750], [15_800, 0], [14_300, -750], [14_300, 750]],
            ),
            // High-impedance output, pointing down.
            on_row(
                row,
                &[[20_720, 610], [22_160, 610], [21_440, -610], [20_720, 610]],
            ),
        ]);
    }
    Package {
        contacts: L6374FP,
        lines,
    }
}

fn dual_inverter() -> Package {
    let mut lines: Vec<_> = [-4_445, -11_430, -19_050]
        .into_iter()
        .map(|row| on_row(row, &[[0, 0], [15_240, 0]]))
        .collect();
    for row in INVERTER_ROWS {
        lines.push(on_row(
            row,
            &[[6_400, 1_220], [8_840, 0], [6_400, -1_220], [6_400, 1_220]],
        ));
    }
    Package {
        contacts: MC3488A,
        lines,
    }
}

fn balanced_driver() -> Package {
    let mut lines = vec![
        on_row(-12_700, &[[0, 0], [20_320, 0]]),
        // The direction triangle sits midway between the two outputs.
        on_row(
            -8_890,
            &[[7_320, 1_380], [10_080, 0], [7_320, -1_380], [7_320, 1_380]],
        ),
    ];
    for row in BALANCED_ROWS {
        lines.extend([
            on_row(row, &[[11_210, 0], [12_470, 0]]),
            on_row(
                row,
                &[
                    [12_470, 500],
                    [14_730, 500],
                    [14_730, -500],
                    [12_470, -500],
                    [12_470, 500],
                ],
            ),
            on_row(row, &[[14_730, 0], [15_920, 0]]),
        ]);
    }
    Package {
        contacts: DRV135UA,
        lines,
    }
}

#[test]
fn cern_industrial_serial_and_balanced_drivers() -> Result<(), String> {
    check_devices(
        LIBRARY,
        STYLE,
        &[
            ("L6374FP", &[industrial_driver()]),
            ("MC3488A", &[dual_inverter()]),
            ("DRV135UA", &[balanced_driver()]),
        ],
    )
}
