use js_sys::Math;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::{decimal, encode, engineering_exponent, parse, power, prefix};

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Scale {
    Linear,
    Logarithmic,
    Decibels,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) enum Notation {
    General,
    Fixed,
    Scientific,
    Decimal,
    Engineering,
    ArchiveScientific,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Axis {
    lower: f64,
    upper: f64,
    manual_scale: bool,
    title: String,
    pub scale: Scale,
    pub divisions: u32,
    pub precision: u8,
    pub number_format: Notation,
    divide_by_factor: f64,
}

#[derive(Deserialize)]
struct Source {
    #[serde(default)]
    title: String,
    #[serde(default)]
    logarithmic: bool,
    #[serde(default)]
    decibels: bool,
    range: Option<[f64; 2]>,
    formatting: Option<Value>,
}

const fn fallback(logarithmic: bool) -> [f64; 2] {
    if logarithmic { [1.0, 10.0] } else { [0.0, 1.0] }
}

impl Source {
    fn presentation(&self) -> Value {
        let font = json!({
            "family": "Arial", "sizePoints": 10, "bold": false, "italic": false,
            "underline": false, "strikeout": false, "color": null
        });
        let [lower, upper] = self.range.unwrap_or_else(|| fallback(self.logarithmic));
        let scale = if self.decibels {
            "decibels"
        } else if self.logarithmic {
            "logarithmic"
        } else {
            "linear"
        };
        let mut axis = json!({
            "title": self.title, "lower": lower, "upper": upper, "scale": scale,
            "divisions": 5, "precision": 5, "numberFormat": "general",
            "divideByFactor": 1, "manualScale": self.range.is_some(),
            "axisFont": font, "numberFont": font
        });
        if let (Some(target), Some(Value::Object(settings))) =
            (axis.as_object_mut(), &self.formatting)
        {
            target.extend(settings.clone());
        }
        axis
    }
}

#[wasm_bindgen]
pub fn plot_default_axes(data: &str) -> Result<String, JsError> {
    let [x, y]: [Source; 2] = parse(data)?;
    encode(&json!({"x": x.presentation(), "y": y.presentation()}))
}

// Decibel samples and saved limits are already in dB.
#[wasm_bindgen]
pub fn plot_forward(value: f64, logarithmic: bool) -> f64 {
    if logarithmic {
        Math::log10(value)
    } else {
        value
    }
}

#[wasm_bindgen]
pub fn plot_inverse(value: f64, logarithmic: bool) -> f64 {
    if logarithmic { power(value) } else { value }
}

#[wasm_bindgen]
pub fn plot_valid_point(x: f64, y: f64, log_x: bool, log_y: bool) -> bool {
    plot_forward(x, log_x).is_finite() && plot_forward(y, log_y).is_finite()
}

pub fn round_limits(low: f64, high: f64, divisions: f64, logarithmic: bool) -> [f64; 2] {
    let interval = if logarithmic {
        1.0
    } else {
        let step = (high - low) / divisions;
        let unit = power(Math::log10(step).floor());
        unit * [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .find(|multiple| multiple * unit >= step)
            .unwrap_or(10.0)
    };
    let min = (low / interval).floor() * interval;
    let max = (high / interval).ceil() * interval;
    let lower = plot_inverse(min, logarithmic);
    let upper = plot_inverse(max, logarithmic);
    let coordinate_span = max - min;
    let value_span = upper - lower;
    if !coordinate_span.is_finite()
        || !value_span.is_finite()
        || min > low
        || max < high
        || lower >= upper
        || (logarithmic && lower <= 0.0)
    {
        [low, high]
    } else {
        [min, max]
    }
}

#[wasm_bindgen]
pub fn plot_round_limits(low: f64, high: f64, divisions: f64, logarithmic: bool) -> Vec<f64> {
    round_limits(low, high, divisions, logarithmic).into()
}

#[derive(Deserialize)]
struct Event {
    time: f64,
}

#[derive(Deserialize)]
struct Lane {
    events: Vec<Event>,
}

impl Axis {
    pub(super) fn inverse(&self, value: f64) -> f64 {
        plot_inverse(value, self.scale == Scale::Logarithmic)
    }

    fn forward(&self, value: f64) -> f64 {
        plot_forward(value, self.scale == Scale::Logarithmic)
    }

    // Zero is the archive's request to scale by the first nonzero bound.
    pub(super) fn factor(&self, low: f64, high: f64) -> f64 {
        if self.divide_by_factor != 0.0 {
            return self.divide_by_factor;
        }
        let automatic = power(engineering_exponent(if low == 0.0 { high } else { low }));
        if automatic.is_finite() && automatic > 0.0 {
            automatic
        } else {
            1.0
        }
    }

    #[allow(clippy::float_cmp)] // Coincident event times require symmetric padding.
    fn limits(&self, lanes: &[Lane]) -> [f64; 2] {
        let log = self.scale == Scale::Logarithmic;
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for lane in lanes {
            if let Some(first) = lane.events.iter().find(|event| !log || event.time > 0.0)
                && let Some(last) = lane.events.last()
            {
                low = low.min(first.time);
                high = high.max(last.time);
            }
        }
        if low < high && (high - low).is_finite() && self.forward(low) < self.forward(high) {
            return [low, high];
        }
        if low == high {
            let pad = if log {
                0.5
            } else {
                (low.abs() / 10.0).max(0.5)
            };
            let middle = self.forward(low);
            let min = self.inverse(middle - pad);
            let max = self.inverse(middle + pad);
            if min.is_finite() && max.is_finite() && min < max && (!log || min > 0.0) {
                return [min, max];
            }
        }
        fallback(log)
    }
}

#[wasm_bindgen]
pub fn plot_digital_domain(lanes: &str, data: &str, adjust: bool) -> Result<Vec<f64>, JsError> {
    let axis: Axis = parse(data)?;
    if axis.manual_scale {
        return Ok(vec![axis.lower, axis.upper]);
    }
    let [low, high] = axis.limits(&parse::<Vec<Lane>>(lanes)?);
    if !adjust {
        return Ok(vec![low, high]);
    }
    let limits = round_limits(
        axis.forward(low),
        axis.forward(high),
        f64::from(axis.divisions),
        axis.scale == Scale::Logarithmic,
    );
    Ok(limits.map(|v| axis.inverse(v)).into())
}

#[wasm_bindgen]
#[allow(clippy::float_cmp)] // A saved divisor other than exactly one disables auto-scaling.
pub fn plot_transient_axis(
    data: &str,
    low: f64,
    high: f64,
    quantity: &str,
    unit: &str,
) -> Result<Option<String>, JsError> {
    let axis: Axis = parse(data)?;
    if axis.scale != Scale::Linear
        || axis.number_format != Notation::General
        || axis.divide_by_factor != 1.0
        || axis.manual_scale
    {
        return Ok(None);
    }
    let exponent = engineering_exponent(low.abs().max(high.abs()));
    prefix(exponent)
        .map(|p| {
            encode(&json!({
                "title": format!("{quantity} [{p}{unit}]"),
                "divideByFactor": power(exponent)
            }))
        })
        .transpose()
}

#[wasm_bindgen]
#[allow(clippy::float_cmp)] // Use the unscaled caption only for a unit multiplier.
pub fn plot_axis_title(
    data: &str,
    suffix: Option<String>,
    min: f64,
    max: f64,
) -> Result<String, JsError> {
    let axis: Axis = parse(data)?;
    let Some(suffix) = suffix else {
        return Ok(axis.title);
    };
    let factor = axis.factor(axis.inverse(min), axis.inverse(max));
    if factor == 1.0 {
        return Ok(axis.title);
    }
    let Some(caption) = axis
        .title
        .strip_suffix(suffix.as_str())
        .filter(|_| !suffix.is_empty())
    else {
        return Ok(format!("{} × {}", axis.title, decimal(factor)));
    };
    let exponent = Math::round(Math::log10(factor));
    if (factor / power(exponent) - 1.0).abs() < 1e-12
        && let Some(p) = prefix(exponent)
    {
        return Ok(format!("{caption}{p}{suffix}"));
    }
    Ok(format!("{caption}{} {suffix}", decimal(factor)))
}
