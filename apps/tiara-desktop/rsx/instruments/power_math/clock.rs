use crate::instruments::power::{Tick, interval};
use js_sys::{Math, Number, RangeError};
use wasm_bindgen::prelude::*;

const PS_PER_SECOND: u64 = 1_000_000_000_000;
pub(in crate::instruments) const LIMIT: u64 = 1_000_000 * PS_PER_SECOND;
pub(in crate::instruments) const MAX_SAFE_NUMBER: u64 = (1 << 53) - 1;

#[wasm_bindgen]
#[allow(
    clippy::missing_const_for_fn,
    reason = "wasm-bindgen cannot export const functions"
)]
pub fn power_clock_limit() -> u64 {
    LIMIT
}

fn invalid() -> RangeError {
    RangeError::new("Invalid DC bench timestamp.")
}

fn overflow() -> RangeError {
    RangeError::new("DC bench timestamp exceeds the clock.")
}

fn numeric(value: &JsValue) -> Result<u64, RangeError> {
    if !Number::is_safe_integer(value) {
        return Err(invalid());
    }
    let number = value.as_f64().ok_or_else(invalid)?;
    if number < 0.0 {
        return Err(invalid());
    }
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation,
        reason = "Validated safe nonnegative JS integer"
    )]
    Ok(number as u64)
}

#[wasm_bindgen]
pub fn power_tick_ps(value: &JsValue) -> Result<u64, RangeError> {
    let Some(text) = value.as_string() else {
        return numeric(value);
    };
    if !(1..=19).contains(&text.len()) || !text.bytes().all(|c| c.is_ascii_digit()) {
        return Err(invalid());
    }
    let ps = text.parse::<u64>().map_err(|_| invalid())?;
    if ps > LIMIT {
        return Err(overflow());
    }
    Ok(ps)
}

fn transport(ps: u64) -> JsValue {
    if ps <= MAX_SAFE_NUMBER {
        #[allow(
            clippy::cast_precision_loss,
            reason = "Transport uses doubles only for exact integers"
        )]
        JsValue::from_f64(ps as f64)
    } else {
        JsValue::from_str(&ps.to_string())
    }
}

// Read the original decimal representation to catch oversized BigInts before
// the wasm-bindgen u64 conversion could truncate them to a valid timestamp.
#[wasm_bindgen]
pub fn power_tick(text: &str) -> Result<JsValue, RangeError> {
    text.parse::<u64>()
        .ok()
        .filter(|ps| *ps <= LIMIT)
        .map(transport)
        .ok_or_else(overflow)
}

#[wasm_bindgen]
pub fn power_seconds(value: &JsValue) -> Result<String, RangeError> {
    Ok(Tick::Numeric(power_tick_ps(value)?).seconds())
}

#[wasm_bindgen]
pub fn power_reading(value: &JsValue) -> Result<String, RangeError> {
    Ok(interval(power_tick_ps(value)?))
}

// Keep the entire mantissa until the decimal scale is known. A partial tick
// must be rejected even beyond the safe integer range of binary64.
pub(in crate::instruments) fn advance(input: &str) -> Option<u64> {
    let text = input.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if text.len() > 32 {
        return None;
    }
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((base, power)) => (base, power.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let scale = exponent
        .checked_add(12)?
        .checked_sub(i32::try_from(fraction.len()).ok()?)?;
    if !(-32..=18).contains(&scale) {
        return None;
    }
    let digits = whole
        .bytes()
        .chain(fraction.bytes())
        .try_fold(0_u128, |value, byte| {
            byte.is_ascii_digit()
                .then(|| value * 10 + u128::from(byte - b'0'))
        })?;
    let factor = 10_u128.pow(scale.unsigned_abs());
    let ps = if scale >= 0 {
        digits.checked_mul(factor)?
    } else {
        if !digits.is_multiple_of(factor) {
            return None;
        }
        digits / factor
    };
    u64::try_from(ps)
        .ok()
        .filter(|&value| (1..=LIMIT).contains(&value))
}

#[wasm_bindgen]
pub fn power_advance(input: &str) -> JsValue {
    advance(input).map_or(JsValue::NULL, transport)
}

#[wasm_bindgen]
pub fn power_duration(seconds: &[f64]) -> Result<String, RangeError> {
    let mut total = 0_u128;
    for &value in seconds {
        let text = Number::from(value)
            .to_string_with_radix(10)
            .map_err(|_| invalid())?;
        let ticks = match advance(&String::from(text)) {
            Some(ps) => ps,
            None => numeric(&JsValue::from_f64(Math::round(value * 1e12)))?,
        };
        total += u128::from(ticks);
    }
    // A program preview can span multiple complete clock intervals.
    let seconds = total / u128::from(PS_PER_SECOND);
    let remainder = total % u128::from(PS_PER_SECOND);
    let value = format!("{seconds}.{remainder:012}");
    Ok(format!(
        "{} s",
        value.trim_end_matches('0').trim_end_matches('.')
    ))
}
