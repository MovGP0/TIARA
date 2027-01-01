use serde_json::{Value, json};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

pub(super) const MAX_SOURCE: u32 = 64 * 1024;
const INVALID: &str = "Invalid op-amp settings.";
const TERMINALS: &str = "Enter the .SUBCKT name and assign every terminal.";
const PINS: [&str; 5] = [
    "positive",
    "negative",
    "output",
    "positiveRail",
    "negativeRail",
];

#[wasm_bindgen]
pub fn new_filter_spice(source: &str) -> String {
    json!({
        "type": "spice",
        "model": "",
        "source": source,
        "positive": "",
        "negative": "",
        "output": ""
    })
    .to_string()
}

#[wasm_bindgen]
pub fn check_filter_source_size(bytes: f64) -> Result<(), JsError> {
    if bytes > f64::from(MAX_SOURCE) {
        return Err(JsError::new("SPICE source exceeds 64 KiB."));
    }
    Ok(())
}

#[wasm_bindgen]
pub fn validate_filter_source(source: &str) -> Result<(), JsError> {
    if source.trim().is_empty() || source.contains('\0') {
        return Err(JsError::new("Provide a SPICE model as plain text."));
    }
    check_filter_source_size(f64::from(u32::try_from(source.len())?))
}

fn terminal(input: &Value) -> Result<&str, JsError> {
    input
        .as_str()
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_whitespace))
        .ok_or_else(|| JsError::new(TERMINALS))
}

pub(super) fn specification(amp: &Value) -> Result<Value, JsError> {
    let fields = amp.as_object().ok_or_else(|| JsError::new(INVALID))?;
    match amp["type"].as_str() {
        Some("ideal" | "standard") => {
            if fields.len() != 1 {
                return Err(JsError::new("Unexpected op-amp settings."));
            }
            return Ok(amp.clone());
        }
        Some("spice") => {}
        _ => return Err(JsError::new(INVALID)),
    }
    if fields.keys().any(|name| {
        !matches!(name.as_str(), "type" | "model" | "source" | "supply")
            && !PINS.contains(&name.as_str())
    }) {
        return Err(JsError::new(INVALID));
    }
    let source = amp["source"]
        .as_str()
        .ok_or_else(|| JsError::new(INVALID))?;
    validate_filter_source(source)?;
    terminal(&amp["model"])?;
    let rails = ["positiveRail", "negativeRail", "supply"]
        .iter()
        .any(|name| fields.contains_key(*name));
    let pins = if rails { &PINS[..] } else { &PINS[..3] };
    let mut assigned = pins
        .iter()
        .map(|&name| terminal(&amp[name]).map(str::to_uppercase))
        .collect::<Result<Vec<_>, _>>()?;
    assigned.sort_unstable();
    assigned.dedup();
    if assigned.len() != pins.len() {
        return Err(JsError::new(
            "Assign a different .SUBCKT terminal to each pin.",
        ));
    }

    let mut spec = amp.clone();
    if rails {
        let supply = amp["supply"]
            .as_str()
            .ok_or_else(|| JsError::new("Enter the supply voltage for both rails."))?;
        spec["supply"] = super::value("Supply", supply, "V")?.into();
    }
    Ok(spec)
}
