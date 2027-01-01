//! Shared calculations for result views, saved axes and vector labels.
mod axes;
mod fonts;
mod phasor;
mod ticks;

use js_sys::{Math, Number};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

fn parse<T: DeserializeOwned>(source: &str) -> Result<T, JsError> {
    Ok(serde_json::from_str(source)?)
}

fn encode(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}

// Use the host math functions at decade boundaries. A one-ulp difference
// there can change the selected prefix or the number of grid lines.
fn power(exponent: f64) -> f64 {
    Math::pow(10.0, exponent)
}

fn engineering_exponent(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else {
        (Math::log10(value.abs()) / 3.0).floor() * 3.0
    }
}

const fn prefix(exponent: f64) -> Option<&'static str> {
    match exponent {
        -12.0 => Some("p"),
        -9.0 => Some("n"),
        -6.0 => Some("µ"),
        -3.0 => Some("m"),
        0.0 => Some(""),
        3.0 => Some("k"),
        6.0 => Some("M"),
        9.0 => Some("G"),
        12.0 => Some("T"),
        _ => None,
    }
}

fn decimal(value: f64) -> String {
    Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn exponential(value: f64, precision: u8) -> String {
    Number::from(value)
        .to_exponential(precision)
        .map_or_else(|_| decimal(value), String::from)
}

pub use axes::{plot_forward, round_limits};
