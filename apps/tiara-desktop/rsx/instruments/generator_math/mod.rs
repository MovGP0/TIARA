//! Resolve optimistic edits and acknowledged edits with the same carrier rules.
use super::controls::{Mode, Shape};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

mod edit;

const MAX_POINTS: u32 = 8192;
const MIN_SLOPE: f64 = 10e-9;

const fn limit(shape: Shape) -> f64 {
    match shape {
        Shape::Pulse => 15e6,
        Shape::Ramp => 500e3,
        Shape::Arbitrary | Shape::Harmonic => 10e6,
        Shape::Sine | Shape::Square | Shape::Noise | Shape::Dc => 25e6,
    }
}

fn modulation() -> Value {
    json!({
        "kind":"am", "source":"internal", "waveform":"sine", "rateHz":100,
        "depthPercent":100, "suppressed":false, "deviationHz":1000, "deviationDegrees":90,
        "widthDeviationSeconds":0.0002, "alternateVpp":2, "hopHz":10000,
        "alternateDegrees":180, "inverted":false, "externalRateHz":1000,
        "externalVolts":[-5,0,5,0], "bits":[false,true]
    })
}

fn sum() -> Value {
    json!({"enabled":false, "source":"sine", "frequencyHz":1000, "ratioPercent":10})
}

fn sweep() -> Value {
    json!({
        "kind":"linear", "points":2, "startHoldSeconds":0, "stopHoldSeconds":0,
        "returnSeconds":0, "markerHz":null, "trigger":"internal", "falling":false
    })
}

fn burst() -> Value {
    json!({
        "kind":"finite", "trigger":"internal", "falling":false, "delaySeconds":0,
        "idle":"center", "idlePoint":0
    })
}

fn sync_output() -> Value {
    json!({"enabled":true, "inverted":false, "delaySeconds":0})
}

#[wasm_bindgen]
pub fn generator_defaults() -> String {
    let mut limits = json!({});
    for shape in [
        Shape::Sine,
        Shape::Square,
        Shape::Pulse,
        Shape::Ramp,
        Shape::Arbitrary,
        Shape::Dc,
        Shape::Noise,
        Shape::Harmonic,
    ] {
        if let Value::String(key) = json!(shape) {
            limits[key] = json!(limit(shape));
        }
    }
    let relation = json!({"enabled":false,"kind":"deviation","value":0});
    json!({
        "frequencyLimit":limits, "defaultModulation":modulation(), "defaultSum":sum(),
        "defaultBurst":burst(), "defaultSweep":sweep(), "defaultSyncOutput":sync_output(),
        "defaultCoupling":{"frequency":relation, "amplitude":relation,"phase":relation},
        "defaultCounter":{
            "gateSeconds":0.00131, "measure":"frequency", "coupling":"ac", "levelVolts":0,
            "sensitivityPercent":25, "hfSuppression":false, "statistics":false, "display":"digital"
        }
    })
    .to_string()
}

#[wasm_bindgen]
#[allow(
    clippy::missing_const_for_fn,
    reason = "wasm-bindgen exports cannot be const"
)]
pub fn generator_coupled(frequency: bool, amplitude: bool, phase: bool) -> bool {
    frequency || amplitude || phase
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Carrier {
    mode: Mode,
    shape: Shape,
    sample_rate_hz: Option<f64>,
    frequency_hz: f64,
    duty_percent: f64,
    rise_seconds: Option<f64>,
    fall_seconds: Option<f64>,
}

impl Carrier {
    const fn can_sum(&self) -> bool {
        matches!(self.mode, Mode::Continuous)
            && !matches!(self.shape, Shape::Noise | Shape::Dc)
            && !(matches!(self.shape, Shape::Arbitrary) && self.sample_rate_hz.is_some())
    }

    const fn fm(&self) -> f64 {
        self.frequency_hz
            .min(limit(self.shape) + 1000.0 - self.frequency_hz)
    }

    fn pwm(&self) -> f64 {
        generator_pwm(
            self.frequency_hz,
            self.duty_percent,
            self.rise_seconds,
            self.fall_seconds,
        )
    }
}

fn parse<'a, T: Deserialize<'a>>(input: &'a str) -> Result<T, JsError> {
    serde_json::from_str(input).map_err(Into::into)
}

#[wasm_bindgen]
pub fn generator_carrier(query: &str, points: u32) -> Result<bool, JsError> {
    let carrier: Carrier = parse(query)?;
    Ok(carrier.mode == Mode::Continuous
        && match carrier.shape {
            Shape::Sine | Shape::Square | Shape::Ramp => true,
            Shape::Arbitrary => carrier.sample_rate_hz.is_none() && points <= MAX_POINTS,
            _ => false,
        })
}

#[wasm_bindgen]
pub fn generator_sum(query: &str) -> Result<bool, JsError> {
    Ok(parse::<Carrier>(query)?.can_sum())
}

#[wasm_bindgen]
pub fn generator_fm(query: &str) -> Result<f64, JsError> {
    Ok(parse::<Carrier>(query)?.fm())
}

#[wasm_bindgen]
#[allow(
    clippy::suboptimal_flops,
    reason = "Preserve the device entry calculation at inclusive floating-point boundaries"
)]
pub fn generator_pwm(frequency: f64, duty: f64, rise: Option<f64>, fall: Option<f64>) -> f64 {
    let rise = rise.unwrap_or(MIN_SLOPE);
    let fall = fall.unwrap_or(MIN_SLOPE);
    let period = frequency.recip();
    let width = duty / (100.0 * frequency);
    // Keep inclusive limits tolerant of a duty-to-width conversion, but
    // require the low interval to be strictly longer than 32 ns.
    let tolerance = 8.0 * f64::EPSILON;
    let min = 16e-9_f64.max(period * 0.00001).max(rise.max(fall) / 0.625) * (1.0 - tolerance);
    let max = (period * (1.0 - 2.0 * tolerance) - 32e-9)
        .min(period * 0.99999 * (1.0 + tolerance))
        .min(period * (1.0 + tolerance) - 0.625 * (rise + fall));
    (width - min).min(max - width).max(0.0)
}

#[wasm_bindgen]
#[allow(
    clippy::missing_const_for_fn,
    reason = "wasm-bindgen exports cannot be const"
)]
pub fn generator_minimum_period(cycles: f64, frequency: f64) -> f64 {
    cycles / frequency + 1e-6
}
