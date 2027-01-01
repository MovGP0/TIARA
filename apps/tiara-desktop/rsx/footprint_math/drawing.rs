use super::{Point, encode};
use js_sys::{Math, Number};
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct Face {
    layer: String,
    size_mm: Point,
    offset_mm: Point,
    shape: String,
    corner_radius_mm: Option<f64>,
}

#[derive(Deserialize)]
struct Pad {
    size_mm: Point,
    shape: String,
    #[serde(default)]
    has_shape_overrides: bool,
    corner_radius_mm: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Land {
    delta: Point,
    chamfer: Vec<String>,
    chamfer_ratio: f64,
    mask: f64,
    paste: Point,
    anchor: Option<String>,
    stacked: bool,
}

fn number(value: f64) -> String {
    Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

#[wasm_bindgen]
pub fn footprint_number(value: f64) -> String {
    let rounded = Number::from(value)
        .to_fixed(5)
        .ok()
        .and_then(|s| String::from(s).parse().ok())
        .unwrap_or(value);
    number(rounded)
}

#[wasm_bindgen]
pub fn footprint_belongs(layers: Vec<String>, layer: &str) -> bool {
    let wildcard = format!(
        "*.{}",
        layer.split_once('.').map_or("", |(_, suffix)| suffix)
    );
    layers.into_iter().any(|entry| {
        entry == layer
            || entry == wildcard
            || (entry == "F&B.Cu" && matches!(layer, "F.Cu" | "B.Cu"))
    })
}

#[wasm_bindgen]
pub fn footprint_face_layer(layers: Vec<String>, layer: &str, resolved: bool) -> String {
    if resolved && matches!(layer, "F.Mask" | "B.Mask") && footprint_belongs(layers, layer) {
        format!("{}.Cu", &layer[..1])
    } else {
        layer.to_owned()
    }
}

impl Face {
    fn unverified(&self) -> bool {
        match self.shape.as_str() {
            "circle" | "rect" | "oval" => false,
            "roundrect" => !self
                .corner_radius_mm
                .is_some_and(|r| r >= 0.0 && r <= self.size_mm[0].min(self.size_mm[1]) / 2.0),
            _ => true,
        }
    }
}

#[wasm_bindgen]
pub fn footprint_faces(faces: &str, layer: &str) -> Result<String, JsError> {
    let contours: Vec<Face> = serde_json::from_str(faces)?;
    let selection: Vec<_> = contours
        .iter()
        .enumerate()
        .filter(|(_, face)| layer == "all" || face.layer == layer)
        .map(|(index, face)| (index, face.unverified()))
        .collect();
    encode(&selection)
}

#[wasm_bindgen]
pub fn footprint_face_description(input: &str) -> Result<String, JsError> {
    let face: Face = serde_json::from_str(input)?;
    let shape = if face.shape == "custom" {
        "outline unverified"
    } else {
        face.shape.as_str()
    };
    let [width, height] = face.size_mm.map(footprint_number);
    let radius = face
        .corner_radius_mm
        .map_or_else(String::new, |r| format!(" · R {} mm", footprint_number(r)));
    let offset = if face.offset_mm.iter().any(|&v| v != 0.0) {
        let [x, y] = face.offset_mm.map(footprint_number);
        format!(" · local offset {x}, {y} mm")
    } else {
        String::new()
    };
    Ok(format!(
        "{} {shape} {width} × {height} mm{radius}{offset}",
        face.layer
    ))
}

fn push_unique(layers: &mut Vec<String>, name: String) {
    if !layers.contains(&name) {
        layers.push(name);
    }
}

#[wasm_bindgen]
pub fn footprint_stack_layers(faces: Vec<String>, copper: Vec<String>) -> Vec<String> {
    let mut result = Vec::new();
    for layer in faces {
        push_unique(&mut result, layer);
    }
    if !result.is_empty() {
        for layer in copper {
            if layer.ends_with(".Cu") && !layer.contains(['*', '&']) {
                push_unique(&mut result, layer);
            }
        }
    }
    result
}

#[wasm_bindgen]
pub fn footprint_layers(extra: Vec<String>) -> Vec<String> {
    let mut result = vec!["F.Cu", "B.Cu", "F.Mask", "B.Mask", "F.Paste", "B.Paste"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    for layer in extra {
        push_unique(&mut result, layer);
    }
    result
}

fn pair(x: f64, y: f64) -> String {
    format!("{},{}", number(x), number(y))
}

// KiCad delta X changes side heights, and delta Y changes horizontal widths.
fn trapezoid(width: f64, height: f64, [dx, dy]: Point) -> String {
    format!(
        "M{}L{}L{}L{}Z",
        pair((dy - width) / 2.0, (-height - dx) / 2.0),
        pair((width - dy) / 2.0, (dx - height) / 2.0),
        pair(width.midpoint(dy), (height - dx) / 2.0),
        pair((-width - dy) / 2.0, height.midpoint(dx)),
    )
}

fn corners(width: f64, height: f64, radius: f64, land: &Land) -> String {
    let x = width / 2.0;
    let y = height / 2.0;
    let cut = width.min(height) * land.chamfer_ratio;
    let bevels = ["top_left", "top_right", "bottom_right", "bottom_left"]
        .map(|name| land.chamfer.iter().any(|s| s == name));
    let [tl, tr, br, bl] = bevels.map(|bevel| if bevel { cut } else { radius });
    let turn = |bevel: bool| {
        if bevel || radius == 0.0 {
            "L".into()
        } else {
            format!("A{} 0 0 1 ", pair(radius, radius))
        }
    };
    format!(
        "M{}L{}{}{}L{}{}{}L{}{}{}L{}{}{}Z",
        pair(-x + tl, -y),
        pair(x - tr, -y),
        turn(bevels[1]),
        pair(x, -y + tr),
        pair(x, y - br),
        turn(bevels[2]),
        pair(x - br, y),
        pair(-x + bl, y),
        turn(bevels[3]),
        pair(-x, y - bl),
        pair(-x, -y + tl),
        turn(bevels[0]),
        pair(-x + tl, -y)
    )
}

#[wasm_bindgen]
pub fn footprint_pad_view(input: &str, layer: &str) -> Result<String, JsError> {
    let (pad, land): (Pad, Option<Land>) = serde_json::from_str(input)?;
    let stacked = land.is_some();
    let extra = land.unwrap_or_default();
    let shape = extra.anchor.as_deref().unwrap_or(&pad.shape);
    let unknown = extra.stacked
        || (pad.has_shape_overrides && extra.chamfer.is_empty())
        || (!stacked && shape == "trapezoid")
        || !matches!(
            shape,
            "oval" | "circle" | "rect" | "roundrect" | "trapezoid"
        );
    let [mx, my] = if layer.ends_with(".Mask") {
        [extra.mask; 2]
    } else if layer.ends_with(".Paste") {
        extra.paste
    } else {
        [0.0; 2]
    };
    let [width, height] = pad.size_mm;
    let w = 2.0_f64.mul_add(mx, width);
    let h = 2.0_f64.mul_add(my, height);
    let r = w.min(h) / 2.0;
    let radius = if matches!(shape, "oval" | "circle") {
        r
    } else {
        r.min((pad.corner_radius_mm.unwrap_or_default() + mx.min(my)).max(0.0))
    };
    let mut view = json!({"w":w,"h":h,"radius":radius,"unknown":unknown,"mx":mx,"my":my});
    if stacked && shape == "trapezoid" {
        view["path"] = Value::String(trapezoid(w, h, extra.delta));
    } else if !extra.chamfer.is_empty() {
        view["path"] = Value::String(corners(w, h, radius, &extra));
    }
    encode(&view)
}

#[wasm_bindgen]
#[allow(
    clippy::suboptimal_flops,
    reason = "Preserve JavaScript rounding across both coordinate transforms"
)]
pub fn footprint_placed(
    x: f64,
    y: f64,
    rotation: f64,
    sx: f64,
    sy: f64,
    tx: f64,
    ty: f64,
) -> Vec<f64> {
    let angle = -rotation * std::f64::consts::PI / 180.0;
    let cos = Math::cos(angle);
    let sin = Math::sin(angle);
    vec![
        tx + x * sx * cos - y * sy * sin,
        ty + x * sx * sin + y * sy * cos,
    ]
}
