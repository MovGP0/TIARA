//! Result readouts preserve solver ordering and the browser's numeric notation.
mod analysis;
mod archive;
mod complex;
mod cursor;
mod nodal;
mod position;
mod progress;

use serde::Deserialize;

const PAGE: usize = 100;
type Point = [f64; 2];

#[derive(Clone, Deserialize, serde::Serialize)]
struct Cursor {
    curve: usize,
    sample: usize,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Cell {
    Number(f64),
    Text(String),
}

impl Cell {
    const fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            Self::Text(_) => None,
        }
    }

    fn text(&self) -> String {
        match self {
            Self::Number(value) => exact(*value),
            Self::Text(text) => text.clone(),
        }
    }
}

fn exact(value: f64) -> String {
    js_sys::Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn precision(value: f64, digits: u8) -> String {
    if !value.is_finite() {
        return "—".into();
    }
    js_sys::Number::from(value)
        .to_precision(digits)
        .map_or_else(|_| exact(value), String::from)
}

fn compact(value: f64, digits: u8) -> String {
    let text = precision(value, digits);
    text.parse::<f64>().map_or(text, exact)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Samples {
    points: Vec<Option<Point>>,
    log_x: bool,
    log_y: bool,
}

impl Samples {
    fn valid(&self, point: Option<Point>) -> Option<Point> {
        point.filter(|[x, y]| (!self.log_x || *x > 0.0) && (!self.log_y || *y > 0.0))
    }
}
