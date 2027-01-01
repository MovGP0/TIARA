use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

use super::{encode, engineering_exponent, exponential, parse, power, prefix};
use crate::phasor_diagram::{angle_arc, difference, snap};

type Point = [f64; 2];

#[wasm_bindgen]
pub fn phasor_arc(segments: &str, pixels: f64, arc: &str) -> Result<String, JsError> {
    let [a, b] = parse(segments)?;
    encode(&angle_arc(a, b, pixels, &parse(arc)?))
}

#[wasm_bindgen]
pub fn phasor_snap(data: &str, distance: f64) -> Result<Vec<f64>, JsError> {
    let (offset, direction, targets): (Point, Point, Vec<Point>) = parse(data)?;
    Ok(snap(offset, direction, targets.into_iter(), distance).into())
}

#[wasm_bindgen]
pub fn phasor_difference(x: f64, y: f64, a: f64, b: f64) -> Vec<f64> {
    difference([x, y], [a, b]).into()
}

#[wasm_bindgen]
pub fn phasor_direction(real: f64, imaginary: f64, normalization: f64) -> Vec<f64> {
    vec![real / normalization, imaginary / normalization]
}

const fn translate([x, y]: Point, [a, b]: Point) -> Point {
    [x + a, y + b]
}

#[wasm_bindgen]
pub fn phasor_sum(x: f64, y: f64, a: f64, b: f64) -> Vec<f64> {
    translate([x, y], [a, b]).into()
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Shape {
    Line { points: Vec<Point> },
    Circle { first: Point, second: Point },
}

#[wasm_bindgen]
pub fn phasor_translate(data: &str, x: f64, y: f64) -> Result<String, JsError> {
    let delta = [x, y];
    match parse(data)? {
        Shape::Line { points } => {
            let moved: Vec<_> = points.into_iter().map(|p| translate(p, delta)).collect();
            encode(&json!({"points": moved}))
        }
        Shape::Circle { first, second } => encode(&json!({
            "first": translate(first, delta), "second": translate(second, delta)
        })),
    }
}

#[derive(Deserialize, serde::Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Head {
    Voltage,
    Current,
    Impedance,
    Power,
    None,
}

impl Head {
    fn for_unit(unit: &str) -> Option<Self> {
        match unit {
            "V" => Some(Self::Voltage),
            "A" => Some(Self::Current),
            "Ω" => Some(Self::Impedance),
            "VA" => Some(Self::Power),
            _ => None,
        }
    }

    const fn unit(self) -> &'static str {
        match self {
            Self::Voltage => "V",
            Self::Current => "A",
            Self::Impedance => "Ω",
            Self::Power => "W",
            Self::None => "",
        }
    }
}

#[wasm_bindgen]
pub fn phasor_style(name: &str, unit: &str, line_width: f64) -> Result<String, JsError> {
    encode(&json!({
        "name": name, "head": Head::for_unit(unit).unwrap_or(Head::Voltage),
        "color": Value::Null, "lineStyle": "solid", "lineWidth": line_width,
        "arc": { "target": Value::Null, "sweep": "smaller", "radius": 30 }
    }))
}

#[wasm_bindgen]
pub fn phasor_label_style(value: Option<f64>) -> u8 {
    match value {
        Some(2.0) => 2,
        Some(3.0) => 3,
        _ => 1,
    }
}

thread_local! {
    static LABEL_NUMBER: js_sys::Function = {
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"maximumSignificantDigits".into(), &6.into());
        let _ = js_sys::Reflect::set(&options, &"useGrouping".into(), &false.into());
        js_sys::Intl::NumberFormat::new(&js_sys::Array::new(), &options).format()
    };
}

fn localized(value: f64) -> String {
    LABEL_NUMBER.with(|format| {
        format
            .call1(&JsValue::UNDEFINED, &value.into())
            .ok()
            .and_then(|result| result.as_string())
            .unwrap_or_else(|| value.to_string())
    })
}

const fn vector_prefix(exponent: f64) -> Option<&'static str> {
    match exponent {
        -30.0 => Some("q"),
        -27.0 => Some("r"),
        -24.0 => Some("y"),
        -21.0 => Some("z"),
        -18.0 => Some("a"),
        -15.0 => Some("f"),
        15.0 => Some("P"),
        18.0 => Some("E"),
        21.0 => Some("Z"),
        24.0 => Some("Y"),
        27.0 => Some("R"),
        30.0 => Some("Q"),
        _ => prefix(exponent),
    }
}

fn engineering(value: f64, unit: &str) -> String {
    let exponent = engineering_exponent(value);
    vector_prefix(exponent).map_or_else(
        || format!("{}{unit}", exponential(value, 5)),
        |p| format!("{}{p}{unit}", localized(value / power(exponent))),
    )
}

#[derive(Deserialize)]
struct Vector {
    name: String,
    unit: String,
    real: f64,
    imaginary: f64,
    amplitude: f64,
    phase: Option<f64>,
}

#[derive(Deserialize)]
struct Style {
    name: String,
    head: Head,
}

impl Vector {
    fn label(&self, style: Option<&Style>, format: u8) -> String {
        let name = style.map_or(&self.name, |s| &s.name);
        let unit = style
            .map_or_else(
                || Head::for_unit(&self.unit).unwrap_or(Head::None),
                |s| s.head,
            )
            .unit();
        if format == 2 {
            let sign = if self.imaginary < 0.0 { "−" } else { "+" };
            let real = engineering(self.real, "");
            let imaginary = engineering(self.imaginary.abs(), "");
            return format!("{name} = ({real} {sign} j·{imaginary}){unit}");
        }
        let amplitude = engineering(self.amplitude, unit);
        if format == 3 {
            let phase = self
                .phase
                .map_or_else(|| "—".into(), |v| format!("{}°", localized(v)));
            return format!("{name} = {amplitude} ∠ {phase}");
        }
        format!("{name} = {amplitude}")
    }
}

#[derive(Deserialize)]
struct LabelQuery {
    labels: BTreeMap<usize, String>,
    styles: BTreeMap<usize, Style>,
    vectors: Vec<Vector>,
    indices: Vec<usize>,
    format: u8,
}

#[wasm_bindgen]
pub fn phasor_labels(data: &str) -> Result<String, JsError> {
    let mut query: LabelQuery = parse(data)?;
    for index in query.indices {
        if let Some(vector) = query.vectors.get(index) {
            query
                .labels
                .entry(index)
                .or_insert_with(|| vector.label(query.styles.get(&index), query.format));
        }
    }
    encode(&query.labels)
}
