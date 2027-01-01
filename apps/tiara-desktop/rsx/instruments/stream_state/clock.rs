use super::{Fields, Reply, error};
use js_sys::Array;
use wasm_bindgen::prelude::*;

pub(super) const LIMIT: u64 = 1_000_000_000_000_000_000;
const EXACT: u64 = 9_007_199_254_740_991;

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Reject numbers beyond the exact nonnegative JS integer range before conversion"
)]
fn integer(value: f64) -> Option<u64> {
    (value.fract() == 0.0 && (0.0..=EXACT as f64).contains(&value)).then_some(value as u64)
}

pub(super) fn previous(value: &JsValue) -> Reply<Option<u64>> {
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    let time = value
        .as_f64()
        .and_then(integer)
        .or_else(|| {
            value
                .as_string()
                .filter(|s| s.len() <= 19 && s.bytes().all(|c| c.is_ascii_digit()))
                .and_then(|s| s.parse().ok())
        })
        .ok_or_else(|| error("Invalid DC bench timestamp."))?;
    if time > LIMIT {
        return Err(error("DC bench timestamp exceeds the clock."));
    }
    Ok(Some(time))
}

pub(super) fn digital_end(mode: &JsValue) -> f64 {
    js_sys::Math::round(mode.field("endSeconds").as_f64().unwrap_or_default() * 1e12)
}

#[allow(
    clippy::cast_precision_loss,
    reason = "Ticks above JS's exact integer range travel as decimal strings"
)]
pub(super) fn ticks<'a>(
    status: &JsValue,
    settings: impl Iterator<Item = &'a JsValue>,
) -> Reply<Array> {
    let invalid = || error("Choose a positive whole number of samples and picoseconds.");
    let mut step = EXACT;
    let mut requested = 0;
    for setting in settings {
        let count = setting
            .field("frames")
            .as_f64()
            .and_then(integer)
            .ok_or_else(invalid)?;
        let spacing = setting
            .field("stepPs")
            .as_f64()
            .and_then(integer)
            .ok_or_else(invalid)?;
        requested = requested.max(count);
        step = step.min(spacing);
    }
    let channels: u64 = status
        .items("devices")
        .iter()
        .map(|d| u64::from(d.items("channels").length()))
        .sum();
    let max = status
        .field("maxFrames")
        .as_f64()
        .and_then(integer)
        .ok_or_else(invalid)?;
    let readings = status
        .field("maxReadings")
        .as_f64()
        .and_then(integer)
        .ok_or_else(invalid)?;
    let count = requested
        .min(max)
        .min(readings.checked_div(channels).unwrap_or(EXACT));
    if count == 0 || step == 0 {
        return Err(invalid());
    }
    let mode = status.field("mode");
    let end = match mode.text("type").as_str() {
        "dc" => LIMIT,
        "digital" => integer(digital_end(&mode)).unwrap_or(EXACT),
        _ => EXACT,
    };
    let times = Array::new();
    let mut previous = previous(&status.field("lastPs"))?;
    while u64::from(times.length()) < count && previous.is_none_or(|t| t < end) {
        let now = previous.map_or(0, |t| (t + step).min(end));
        previous = Some(now);
        let value = if now <= EXACT {
            JsValue::from_f64(now as f64)
        } else {
            now.to_string().into()
        };
        times.push(&value);
    }
    Ok(times)
}
