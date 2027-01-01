//! RF imports use the same validated rows for the mounted front panel and
//! the standalone list readers. Preserve the decimal and unit conventions
//! of the source instrument, including its millihertz numbered lists.
mod flatness;
mod sweep;
mod train;

use js_sys::{Array, JsString, Number};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

pub use flatness::{Correction, corrections};
pub use sweep::{Point, points};
pub use train::{Pulse, pulses};

const ROW_LIMIT: usize = u16::MAX as usize;
const NUMBER: &str = r"[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?";

fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split_inclusive(['\r', '\n'])
        .scan((false, 0usize), |(after_cr, line), raw| {
            if !(*after_cr && raw == "\n") {
                *line += 1;
            }
            *after_cr = raw.ends_with('\r');
            Some((*line, trim(raw)))
        })
        .filter(|(_, line)| !line.is_empty())
}

fn capture(row: &Array<JsString>, index: u32) -> String {
    row.get(index).as_string().unwrap_or_default()
}

fn numeric(row: &Array<JsString>, index: u32) -> f64 {
    Number::parse_float(&capture(row, index))
}

fn serial(text: &str, position: usize) -> bool {
    text.bytes().all(|b| b.is_ascii_digit()) && text.parse::<usize>() == Ok(position)
}

pub fn precision(value: f64, digits: u8) -> f64 {
    Number::from(value)
        .to_precision(digits)
        .map_or(value, |n| Number::parse_float(&String::from(n)))
}

fn as_json<T: Serialize>(rows: Result<T, String>) -> Result<String, JsError> {
    let rows = rows.map_err(|message| JsError::new(&message))?;
    Ok(serde_json::to_string(&rows)?)
}

#[wasm_bindgen]
pub fn rf_train(text: &str) -> Result<String, JsError> {
    as_json(pulses(text))
}

#[wasm_bindgen]
pub fn rf_flatness(text: &str) -> Result<String, JsError> {
    as_json(corrections(text))
}

#[wasm_bindgen]
pub fn rf_sweep_list(text: &str) -> Result<String, JsError> {
    as_json(points(text))
}

#[wasm_bindgen]
pub fn rf_dwell_ps(on: f64, off: f64, repeat: f64) -> f64 {
    (js_sys::Math::round(on * 1e12) + js_sys::Math::round(off * 1e12)) * repeat
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bounds {
    start_hz: f64,
    stop_hz: f64,
    points: f64,
}

#[derive(Deserialize)]
struct Segment {
    enabled: bool,
    #[serde(flatten)]
    bounds: Bounds,
}

#[wasm_bindgen]
pub fn network_bounds(
    start_hz: f64,
    stop_hz: f64,
    points: f64,
    segments: &str,
) -> Result<String, JsError> {
    let segments: Vec<Segment> = serde_json::from_str(segments)?;
    let mut active = segments.into_iter().filter(|s| s.enabled).map(|s| s.bounds);
    let bounds = active.next().map_or(
        Bounds {
            start_hz,
            stop_hz,
            points,
        },
        |first| {
            active.fold(first, |mut current, segment| {
                current.stop_hz = segment.stop_hz;
                current.points += segment.points;
                current
            })
        },
    );
    Ok(serde_json::to_string(&bounds)?)
}
