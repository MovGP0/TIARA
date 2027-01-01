use super::super::{Font, Node, Style, Typeface, parse_lines};
use serde::Serialize;
use std::collections::HashSet;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct Request<'a> {
    text: &'a str,
    scale: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    font: Option<Font>,
}

#[derive(Default)]
struct Plan<'a> {
    seen: HashSet<(Font, u64, &'a str)>,
    requests: Vec<Request<'a>>,
}

impl<'a> Plan<'a> {
    fn add(&mut self, face: Typeface, text: &'a str) {
        if self.seen.insert((face.font, face.scale.to_bits(), text)) {
            self.requests.push(Request {
                text,
                scale: face.scale,
                font: (face.font == Font::Symbol).then_some(face.font),
            });
        }
    }

    fn collect(&mut self, style: &Style, nodes: &'a [Node], face: Typeface) -> Result<(), JsError> {
        if !face.scale.is_finite() || face.scale <= 0.0 {
            return Err(JsError::new(
                "The formatted text font measurement exceeds the supported scale.",
            ));
        }
        self.add(face, "");
        for node in nodes {
            match node {
                Node::Text { value } => self.add(face, value),
                Node::Fraction {
                    numerator: first,
                    denominator: second,
                }
                | Node::Overlay {
                    base: first,
                    accent: second,
                } => {
                    self.collect(style, first, face)?;
                    self.collect(style, second, face)?;
                }
                Node::Exponent { base, exponent } => {
                    self.collect(style, base, face)?;
                    self.collect(
                        style,
                        exponent,
                        Typeface {
                            scale: face.scale * style.exponent_size,
                            ..face
                        },
                    )?;
                }
                Node::Index { base, index } => {
                    self.collect(style, base, face)?;
                    self.collect(
                        style,
                        index,
                        Typeface {
                            scale: face.scale * style.index_size,
                            ..face
                        },
                    )?;
                }
                Node::Symbol { content } => self.collect(
                    style,
                    content,
                    Typeface {
                        font: Font::Symbol,
                        ..face
                    },
                )?,
                Node::Anchor { caption, .. } => self.collect(style, caption, face)?,
            }
        }
        Ok(())
    }
}

#[wasm_bindgen]
pub fn equation_probes(style: &str, lines: &str) -> Result<String, JsError> {
    let style = Style::parse(style)?;
    let lines = parse_lines(lines)?;
    let face = Typeface {
        scale: 1.0,
        font: Font::Text,
    };
    let mut plan = Plan::default();
    plan.add(face, "");
    for line in &lines {
        plan.collect(&style, line, face)?;
    }
    Ok(serde_json::to_string(&plan.requests)?)
}
