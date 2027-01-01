use js_sys::Reflect;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

fn field(value: &JsValue, key: &str) -> JsValue {
    if value.is_null() || value.is_undefined() {
        return JsValue::UNDEFINED;
    }
    Reflect::get(value, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
}

fn flag(value: &JsValue, key: &str) -> bool {
    field(value, key).is_truthy()
}

fn element(value: &JsValue, index: u32) -> JsValue {
    Reflect::get_u32(value, index).unwrap_or(JsValue::UNDEFINED)
}

fn tracked(tracking: &JsValue, index: u32) -> bool {
    element(&field(tracking, "channels"), index).is_truthy()
}

#[wasm_bindgen]
pub fn power_follows(tracking: &JsValue, index: u32) -> bool {
    index < 2 && tracked(tracking, 1 - index) && !tracked(tracking, index)
}

fn sequenced(panel: &JsValue, index: u32) -> bool {
    ["timers", "delayers"].iter().any(|key| {
        let programs = field(panel, key);
        programs.is_truthy() && flag(&element(&programs, index), "enabled")
    })
}

// A recompiled circuit has lost its simulation clock. Never rearm a running
// sequence or energize the follower of an interrupted/tripped output.
// Read the live fields directly rather than copying all waveform samples.
#[wasm_bindgen]
pub fn power_restore_output(panel: &JsValue, index: u32) -> bool {
    let enabled = field(panel, "enabled");
    if !element(&enabled, index).is_truthy() || sequenced(panel, index) {
        return false;
    }
    let settings = field(panel, "settings");
    if field(&settings, "channels").is_undefined() {
        return !flag(panel, "short")
            && !flag(&settings, "dynamic")
            && !flag(&field(&settings, "program"), "list")
            && !flag(&settings, "test");
    }
    if index == 2 {
        return true;
    }
    let tracking = field(&settings, "tracking");
    if !tracking.is_truthy() || !(tracked(&tracking, 0) || tracked(&tracking, 1)) {
        return true;
    }
    index < 2
        && !sequenced(panel, 1 - index)
        && (!flag(&tracking, "output")
            || (!power_follows(&tracking, index) && element(&enabled, 1 - index).is_truthy()))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum PatternProtocol {
    Lanes,
    Parallel { clock: i32 },
    Rs232 { tx: i32 },
    Spi { clock: i32, data: i32, cs: i32 },
    I2c { clock: i32, data: i32 },
}

#[wasm_bindgen]
pub fn pattern_output(
    protocol: &str,
    index: i32,
    lane: Option<bool>,
) -> Result<Option<bool>, JsError> {
    let active = match serde_json::from_str::<PatternProtocol>(protocol)? {
        PatternProtocol::Lanes => return Ok(lane),
        PatternProtocol::Parallel { clock } if index != 16 + clock => return Ok(lane),
        PatternProtocol::Parallel { .. } => true,
        PatternProtocol::Rs232 { tx } => index == tx,
        PatternProtocol::Spi { clock, data, cs } => [clock, data, cs].contains(&index),
        PatternProtocol::I2c { clock, data } => [clock, data].contains(&index),
    };
    Ok(Some(active))
}

#[wasm_bindgen]
pub fn pattern_default_pod() -> String {
    serde_json::json!({
        "bank":"digital","digitalOn":true,"analogOn":true,
        "digitalV":3.3,"analogV":3.3,"rs232V":3.3
    })
    .to_string()
}
