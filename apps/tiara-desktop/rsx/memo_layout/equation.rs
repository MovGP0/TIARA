#[path = "../equation_math/mod.rs"]
mod equation_math;

use std::collections::{HashMap, HashSet};

use js_sys::{Function, Reflect};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

const INVALID_METRIC: &str = "The formatted text font measurement is invalid.";
const INVALID_STYLE: &str = "The formatted text style is invalid.";
const UNSUPPORTED: &str = "This formatted text command is not supported.";

#[derive(Deserialize)]
struct FontBox {
    top: f64,
    bottom: f64,
}

#[derive(Deserialize)]
struct Probe {
    text: String,
    width: f64,
    top: f64,
    bottom: f64,
}

#[wasm_bindgen]
pub struct EquationMetrics {
    above: f64,
    below: f64,
    widths: HashMap<String, f64>,
}

#[wasm_bindgen]
impl EquationMetrics {
    #[wasm_bindgen(constructor)]
    pub fn new(sample: &str, probes: &str) -> Result<Self, JsError> {
        let sample = serde_json::from_str::<FontBox>(sample)
            .ok()
            .filter(|bounds| bounds.bottom > bounds.top)
            .ok_or_else(|| JsError::new("The formatted text font measurement is not ready."))?;
        let mut above = (-sample.top).max(0.0);
        let mut below = sample.bottom.max(0.0);
        let mut widths = HashMap::from([(String::new(), 0.0)]);
        let parsed: Vec<Probe> =
            serde_json::from_str(probes).map_err(|_| JsError::new(INVALID_METRIC))?;
        for probe in parsed {
            if probe.width < 0.0 || probe.bottom < probe.top {
                return Err(JsError::new(INVALID_METRIC));
            }
            above = above.max(-probe.top);
            below = below.max(probe.bottom);
            widths.insert(probe.text, probe.width);
        }
        Ok(Self {
            above,
            below,
            widths,
        })
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const getters"
    )]
    pub fn baseline(&self) -> f64 {
        self.above
    }

    pub fn height(&self) -> f64 {
        self.above + self.below
    }

    pub fn width(&self, text: &str) -> Result<f64, JsError> {
        self.widths
            .get(text)
            .copied()
            .ok_or_else(|| JsError::new("The formatted text font measurement is unavailable."))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Style {
    fraction_distance: f64,
    line_height: f64,
    exponent_size: f64,
    exponent_overlap: f64,
    index_size: f64,
    index_overlap: f64,
    special_overlap: f64,
}

impl Style {
    fn parse(source: &str) -> Result<Self, JsError> {
        serde_json::from_str::<Self>(source)
            .ok()
            .filter(|style| {
                style.fraction_distance >= 0.0
                    && style.line_height > 0.0
                    && style.exponent_size > 0.0
                    && style.exponent_overlap >= 0.0
                    && style.index_size > 0.0
                    && style.index_overlap >= 0.0
                    && style.special_overlap >= 0.0
            })
            .ok_or_else(|| JsError::new(INVALID_STYLE))
    }
}

#[wasm_bindgen]
pub fn validate_equation_style(source: &str) -> Result<(), JsError> {
    Style::parse(source).map(drop)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Node {
    Text {
        value: String,
    },
    Fraction {
        numerator: Vec<Self>,
        denominator: Vec<Self>,
    },
    Exponent {
        base: Vec<Self>,
        exponent: Vec<Self>,
    },
    Index {
        base: Vec<Self>,
        index: Vec<Self>,
    },
    Overlay {
        base: Vec<Self>,
        accent: Vec<Self>,
    },
    Symbol {
        content: Vec<Self>,
    },
    Anchor {
        caption: Vec<Self>,
        destination: String,
    },
}

fn parse_lines(source: &str) -> Result<Vec<Vec<Node>>, JsError> {
    serde_json::from_str(source).map_err(|_| JsError::new(UNSUPPORTED))
}

fn collect<'a>(nodes: &'a [Node], seen: &mut HashSet<&'a str>, strings: &mut Vec<&'a str>) {
    for node in nodes {
        match node {
            Node::Text { value } => {
                if !value.is_empty() && seen.insert(value) {
                    strings.push(value);
                }
            }
            Node::Fraction {
                numerator: first,
                denominator: second,
            }
            | Node::Exponent {
                base: first,
                exponent: second,
            }
            | Node::Index {
                base: first,
                index: second,
            }
            | Node::Overlay {
                base: first,
                accent: second,
            } => {
                collect(first, seen, strings);
                collect(second, seen, strings);
            }
            Node::Symbol { content }
            | Node::Anchor {
                caption: content, ..
            } => collect(content, seen, strings),
        }
    }
}

#[wasm_bindgen]
pub fn equation_strings(source: &str) -> Result<String, JsError> {
    let lines = parse_lines(source)?;
    let mut seen = HashSet::new();
    let mut strings = Vec::new();
    for line in &lines {
        collect(line, &mut seen, &mut strings);
    }
    Ok(serde_json::to_string(&strings)?)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Deserialize, Serialize)]
enum Font {
    Text,
    Symbol,
}

#[derive(Clone, Copy)]
struct Typeface {
    font: Font,
    scale: f64,
}

#[derive(Deserialize, Serialize)]
struct Run {
    x: f64,
    y: f64,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    font: Option<Font>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scale: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    underlined: Option<bool>,
}

#[derive(Deserialize, Serialize)]
struct Bar {
    x: f64,
    y: f64,
    width: f64,
}

#[derive(Deserialize, Serialize)]
struct Link {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    label: String,
    destination: String,
}

#[derive(Default, Deserialize, Serialize)]
struct Drawing {
    width: f64,
    height: f64,
    #[serde(skip)]
    above: f64,
    runs: Vec<Run>,
    bars: Vec<Bar>,
    links: Vec<Link>,
}

impl Drawing {
    fn append(&mut self, mut child: Self, x: f64, y: f64) {
        for run in &mut child.runs {
            run.x += x;
            run.y += y;
        }
        for bar in &mut child.bars {
            bar.x += x;
            bar.y += y;
        }
        for link in &mut child.links {
            link.x += x;
            link.y += y;
        }
        self.runs.append(&mut child.runs);
        self.bars.append(&mut child.bars);
        self.links.append(&mut child.links);
    }

    fn anchor(&mut self, destination: &str) {
        let text: String = self.runs.iter().map(|run| run.text.as_str()).collect();
        let label = text.trim();
        if self.width > 0.0 && !label.is_empty() {
            for run in &mut self.runs {
                run.underlined = Some(true);
            }
            self.links.insert(
                0,
                Link {
                    x: 0.0,
                    y: 0.0,
                    width: self.width,
                    height: self.height,
                    label: label.to_owned(),
                    destination: destination.to_owned(),
                },
            );
        }
    }

    fn fraction(numerator: Self, denominator: Self, gap: f64) -> Self {
        let width = numerator.width.max(denominator.width);
        let y = numerator.height + gap;
        let above = numerator.height + gap / 2.0;
        let mut result = Self {
            width,
            height: y + denominator.height,
            above,
            ..Self::default()
        };
        let left = (width - numerator.width) / 2.0;
        let right = (width - denominator.width) / 2.0;
        result.append(numerator, left, 0.0);
        result.append(denominator, right, y);
        result.bars.push(Bar {
            x: 0.0,
            y: above,
            width,
        });
        result
    }

    fn script(self, child: Self, top: f64, overlay: bool) -> Self {
        let (width, base_x, child_x) = if overlay {
            let width = self.width.max(child.width);
            (
                width,
                (width - self.width) / 2.0,
                (width - child.width) / 2.0,
            )
        } else {
            (self.width + child.width, 0.0, self.width)
        };
        let origin = top.min(0.0);
        let mut result = Self {
            width,
            height: self.height.max(top + child.height) - origin,
            above: self.above - origin,
            ..Self::default()
        };
        result.append(self, base_x, -origin);
        result.append(child, child_x, top - origin);
        result
    }

    fn finite(&self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self
                .runs
                .iter()
                .all(|run| run.x.is_finite() && run.y.is_finite())
            && self
                .bars
                .iter()
                .all(|bar| bar.x.is_finite() && bar.y.is_finite() && bar.width.is_finite())
    }
}

enum Measure<'a> {
    Callback(&'a Function),
    Fonts(&'a equation_math::ScaledMetrics),
}

struct Layout<'a> {
    style: Style,
    measure: Measure<'a>,
}

impl Layout<'_> {
    fn metric(&self, text: &str, face: Typeface) -> Result<(f64, f64), JsValue> {
        let callback = match self.measure {
            Measure::Callback(callback) => callback,
            Measure::Fonts(fonts) => return Ok(fonts.dimensions(face, text)?),
        };
        let family = match face.font {
            Font::Text => "Text",
            Font::Symbol => "Symbol",
        };
        let size = callback.call3(
            &JsValue::UNDEFINED,
            &text.into(),
            &face.scale.into(),
            &family.into(),
        )?;
        let dimension = |name: &str| {
            Reflect::get(&size, &name.into())?
                .as_f64()
                .filter(|v| v.is_finite())
                .ok_or_else(|| JsValue::from(JsError::new(INVALID_METRIC)))
        };
        let width = dimension("width")?;
        let height = dimension("height")?;
        if width < 0.0 || height <= 0.0 {
            return Err(JsError::new(INVALID_METRIC).into());
        }
        Ok((width, height))
    }

    #[allow(
        clippy::suboptimal_flops,
        reason = "Keep the separate SVG overlap and offset rounding steps"
    )]
    fn node(&self, node: &Node, face: Typeface) -> Result<Drawing, JsValue> {
        Ok(match node {
            Node::Text { value } => {
                let (width, height) = self.metric(value, face)?;
                Drawing {
                    width,
                    height,
                    above: height / 2.0,
                    runs: vec![Run {
                        x: 0.0,
                        y: 0.0,
                        text: value.clone(),
                        scale: (face.scale.to_bits() != 1.0_f64.to_bits()).then_some(face.scale),
                        font: matches!(face.font, Font::Symbol).then_some(face.font),
                        underlined: None,
                    }],
                    ..Drawing::default()
                }
            }
            Node::Symbol { content } => self.row(
                content,
                Typeface {
                    font: Font::Symbol,
                    ..face
                },
            )?,
            Node::Anchor {
                caption,
                destination,
            } => {
                let mut result = self.row(caption, face)?;
                result.anchor(destination);
                result
            }
            Node::Fraction {
                numerator,
                denominator,
            } => {
                let numerator = self.row(numerator, face)?;
                let denominator = self.row(denominator, face)?;
                let gap = self.style.fraction_distance * self.metric("", face)?.1;
                Drawing::fraction(numerator, denominator, gap)
            }
            Node::Overlay { base, accent } => {
                let base = self.row(base, face)?;
                let accent = self.row(accent, face)?;
                let top = self.style.special_overlap * base.height - accent.height;
                base.script(accent, top, true)
            }
            Node::Exponent { base, exponent } => {
                let base = self.row(base, face)?;
                let scale = face.scale * self.style.exponent_size;
                let script = self.row(exponent, Typeface { scale, ..face })?;
                let top = self.style.exponent_overlap * base.height - script.height;
                base.script(script, top, false)
            }
            Node::Index { base, index } => {
                let base = self.row(base, face)?;
                let scale = face.scale * self.style.index_size;
                let script = self.row(index, Typeface { scale, ..face })?;
                let top = (1.0 - self.style.index_overlap) * base.height;
                base.script(script, top, false)
            }
        })
    }

    fn row(&self, nodes: &[Node], face: Typeface) -> Result<Drawing, JsValue> {
        let mut above = self.metric("", face)?.1 / 2.0;
        let mut below = above;
        let mut children = Vec::with_capacity(nodes.len());
        for node in nodes {
            let child = self.node(node, face)?;
            above = above.max(child.above);
            below = below.max(child.height - child.above);
            children.push(child);
        }
        let mut result = Drawing {
            height: above + below,
            above,
            ..Drawing::default()
        };
        for child in children {
            let x = result.width;
            let y = above - child.above;
            result.width += child.width;
            result.append(child, x, y);
        }
        Ok(result)
    }
}

#[wasm_bindgen]
pub fn layout_equation(style: &str, lines: &str, measure: &Function) -> Result<String, JsValue> {
    let layout = Layout {
        style: Style::parse(style)?,
        measure: Measure::Callback(measure),
    };
    let result = layout.draw(parse_lines(lines)?)?;
    serde_json::to_string(&result).map_err(|error| JsError::new(&error.to_string()).into())
}

impl Layout<'_> {
    fn draw(&self, lines: Vec<Vec<Node>>) -> Result<Drawing, JsValue> {
        let mut result = Drawing::default();
        let mut y = 0.0;
        for line in lines {
            let row = self.row(
                &line,
                Typeface {
                    font: Font::Text,
                    scale: 1.0,
                },
            )?;
            result.width = result.width.max(row.width);
            result.height = result.height.max(y + row.height);
            let advance = row.height * self.style.line_height;
            result.append(row, 0.0, y);
            y += advance;
        }
        if !result.finite() {
            return Err(JsError::new(
                "The formatted text measurement exceeds the supported layout.",
            )
            .into());
        }
        Ok(result)
    }
}
