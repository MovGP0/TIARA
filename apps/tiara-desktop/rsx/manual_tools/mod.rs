//! Interactive views for the manual footprint editor. Nulls in numeric fields
//! represent incomplete edits and must survive the round trip through history.
use crate::manual_footprint::{Item, Tool, Unit};
use serde_json::Value;

mod canvas;
mod drawing;
pub use drawing::{draw, free_number, moved};
mod properties;

type Point = [f64; 2];
type InputPoint = [Option<f64>; 2];

fn mm(value: f64) -> f64 {
    // Match Math.round, including negative ties and canonical zero.
    let scaled = value * 1e6;
    let rounded = if scaled.fract().total_cmp(&-0.5).is_eq() {
        scaled.ceil()
    } else {
        scaled.round()
    };
    rounded / 1e6 + 0.0
}

const fn factor(unit: Unit) -> f64 {
    match unit {
        Unit::Mm => 1.0,
        Unit::Mil => 0.0254,
    }
}

const fn suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::Mm => "mm",
        Unit::Mil => "mil",
    }
}

fn show(value: Option<f64>, unit: Unit) -> String {
    value.map_or_else(String::new, |n| mm(n / factor(unit)).to_string())
}

fn coordinates(value: &Value) -> InputPoint {
    [value[0].as_f64(), value[1].as_f64()]
}

const fn complete([x, y]: InputPoint) -> Option<Point> {
    if let [Some(a), Some(b)] = [x, y] {
        Some([a, b])
    } else {
        None
    }
}
