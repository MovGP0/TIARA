use super::super::{
    EquationMetrics, Font, INVALID_METRIC, Layout, Measure, Style, Typeface, parse_lines,
};
use serde::Deserialize;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::{Element, SvgTextContentElement};

const INVALID_SCALE: &str = "The formatted text font measurement scale is invalid.";
const MISSING_SAMPLE: &str = "The formatted text font measurement sample is unavailable.";
const MISSING_SCALE: &str = "The formatted text font measurement scale is unavailable.";
const NOT_READY: &str = "The formatted text font measurement is not ready.";

#[derive(Deserialize)]
struct Reading {
    font: Option<Font>,
    scale: f64,
    top: f64,
    bottom: f64,
    text: Option<String>,
    width: Option<f64>,
}

#[wasm_bindgen]
#[derive(Default)]
pub struct ScaledMetrics {
    faces: HashMap<(Font, u64), EquationMetrics>,
}

impl ScaledMetrics {
    fn insert(&mut self, reading: Reading) -> Result<(), JsError> {
        let Reading {
            font,
            scale,
            top,
            bottom,
            text,
            width,
        } = reading;
        let key = (font.unwrap_or(Font::Text), scale.to_bits());
        if let Some(text) = text {
            let face = self
                .faces
                .get_mut(&key)
                .ok_or_else(|| JsError::new(MISSING_SAMPLE))?;
            let width = width
                .filter(|w| *w >= 0.0 && *w < f64::INFINITY && bottom >= top)
                .ok_or_else(|| JsError::new(INVALID_METRIC))?;
            face.above = face.above.max(-top);
            face.below = face.below.max(bottom);
            face.widths.insert(text, width);
        } else {
            if !scale.is_finite() || scale <= 0.0 || self.faces.contains_key(&key) {
                return Err(JsError::new(INVALID_SCALE));
            }
            if bottom <= top {
                return Err(JsError::new(NOT_READY));
            }
            self.faces.insert(
                key,
                EquationMetrics {
                    above: (-top).max(0.0),
                    below: bottom.max(0.0),
                    widths: HashMap::from([(String::new(), 0.0)]),
                },
            );
        }
        Ok(())
    }

    fn face(&self, face: Typeface) -> Result<&EquationMetrics, JsError> {
        self.faces
            .get(&(face.font, face.scale.to_bits()))
            .ok_or_else(|| JsError::new(MISSING_SCALE))
    }

    pub(in super::super) fn dimensions(
        &self,
        face: Typeface,
        text: &str,
    ) -> Result<(f64, f64), JsError> {
        let font = self.face(face)?;
        Ok((font.width(text)?, font.height()))
    }
}

const fn typeface(scale: f64, symbol: bool) -> Typeface {
    Typeface {
        scale,
        font: if symbol { Font::Symbol } else { Font::Text },
    }
}

#[wasm_bindgen]
impl ScaledMetrics {
    #[wasm_bindgen(constructor)]
    pub fn new(samples: &str, probes: &str) -> Result<Self, JsError> {
        let mut result = Self::default();
        for sample in serde_json::from_str::<Vec<Reading>>(samples)
            .map_err(|_| JsError::new(INVALID_SCALE))?
        {
            result.insert(sample)?;
        }
        for probe in serde_json::from_str::<Vec<Reading>>(probes)
            .map_err(|_| JsError::new(INVALID_METRIC))?
        {
            result.insert(probe)?;
        }
        Ok(result)
    }

    pub fn baseline(&self, scale: f64, symbol: bool) -> Result<f64, JsError> {
        Ok(self.face(typeface(scale, symbol))?.baseline())
    }

    pub fn measure(&self, text: &str, scale: f64, symbol: bool) -> Result<Vec<f64>, JsError> {
        let (width, height) = self.dimensions(typeface(scale, symbol), text)?;
        Ok(vec![width, height])
    }
}

/// Read the actual mounted elements. Closed dialogs have zero-height boxes
/// until the host opens them, so leave measurement pending until then.
#[wasm_bindgen]
pub fn measure_equation_svg(
    root: &Element,
    style: &str,
    lines: &str,
) -> Result<Option<String>, JsValue> {
    let sample_nodes = root.query_selector_all("[data-equation-sample]")?;
    if sample_nodes.length() == 0 {
        return Ok(None);
    }
    let mut metrics = ScaledMetrics::default();
    for (nodes, is_text) in [
        (sample_nodes, false),
        (root.query_selector_all("[data-equation-probe]")?, true),
    ] {
        for index in 0..nodes.length() {
            let element = nodes
                .item(index)
                .ok_or_else(|| JsError::new(NOT_READY))?
                .dyn_into::<SvgTextContentElement>()?;
            let rect = element.get_b_box()?;
            if !is_text && rect.height() <= 0.0 {
                return Ok(None);
            }
            let top = f64::from(rect.y());
            let scale = element
                .get_attribute("data-equation-scale")
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| JsError::new(INVALID_SCALE))?;
            metrics.insert(Reading {
                scale,
                font: (element.get_attribute("data-equation-font").as_deref() == Some("Symbol"))
                    .then_some(Font::Symbol),
                top,
                bottom: top + f64::from(rect.height()),
                text: is_text.then(|| {
                    element
                        .get_attribute("data-equation-source")
                        .unwrap_or_default()
                }),
                width: is_text.then(|| f64::from(element.get_computed_text_length())),
            })?;
        }
    }
    let layout = Layout {
        style: Style::parse(style)?,
        measure: Measure::Fonts(&metrics),
    }
    .draw(parse_lines(lines)?)?;
    let baselines = layout
        .runs
        .iter()
        .map(|run| metrics.baseline(run.scale.unwrap_or(1.0), run.font == Some(Font::Symbol)))
        .collect::<Result<Vec<_>, _>>()?;
    let height = metrics.face(typeface(1.0, false))?.height();
    Ok(Some(
        serde_json::json!({"layout":layout,"lineHeight":height,"baselines":baselines}).to_string(),
    ))
}
