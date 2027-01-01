//! Shared calculations for DC outputs, digital patterns and serial instruments.
mod clock;
pub(super) mod decoder;
mod monitor;
pub(super) mod outputs;

use serde::Serialize;
use wasm_bindgen::prelude::*;

fn encode(value: &impl Serialize) -> Result<String, JsError> {
    Ok(serde_json::to_string(value)?)
}

pub(super) use clock::{LIMIT, MAX_SAFE_NUMBER, advance, power_duration};
pub(super) use outputs::power_restore_output;
