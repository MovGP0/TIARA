//! Reusable millimetre paths for one fabrication layer. A clear primitive
//! erases only this layer's pixels before the layer stack is composited.
mod aperture;
pub mod camera;

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use tiara_artwork::{Primitive, PrimitivePolarity};
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, CanvasWindingRule, Path2d};

const COLORS: [&str; 8] = [
    "#e8b04b", "#4fa8e8", "#e5534b", "#57c26a", "#b58cf0", "#e07bc0", "#d8dbe2", "#4dd0c4",
];

#[wasm_bindgen]
pub fn gerber_color(index: usize) -> String {
    COLORS[index % COLORS.len()].to_owned()
}

fn decode<T: DeserializeOwned>(json: &str) -> Result<T, JsValue> {
    serde_json::from_str(json).map_err(|error| JsValue::from_str(&error.to_string()))
}

enum Paint {
    Fill(CanvasWindingRule),
    Stroke(f64),
}

struct Operation {
    path: Path2d,
    paint: Paint,
}

struct Run {
    polarity: PrimitivePolarity,
    operations: Vec<Operation>,
}

const fn polarity(primitive: &Primitive) -> PrimitivePolarity {
    match primitive {
        Primitive::Stroke { polarity, .. }
        | Primitive::Flash { polarity, .. }
        | Primitive::Region { polarity, .. } => *polarity,
    }
}

impl Run {
    // All primitives in a run have the same polarity. Regions retain their
    // own even-odd fill for cut-ins, while flashes and equal-width strokes
    // can share paths. Preserve first occurrence order of stroke widths.
    fn compile(marks: &[Primitive]) -> Result<Self, JsValue> {
        let mut operations = Vec::new();
        let mut strokes: Vec<Operation> = Vec::new();
        let mut widths = HashMap::new();
        let shapes = Path2d::new()?;
        let mut has_shapes = false;
        for mark in marks {
            match mark {
                Primitive::Stroke {
                    start, end, width, ..
                } if *width > 0.0 => {
                    // Canvas prunes zero-length segments. They represent round dots.
                    if start == end {
                        aperture::circle(&shapes, *start, width / 2.0)?;
                        has_shapes = true;
                        continue;
                    }
                    let index = *widths.entry(width.to_bits()).or_insert(strokes.len());
                    if index == strokes.len() {
                        strokes.push(Operation {
                            path: Path2d::new()?,
                            paint: Paint::Stroke(*width),
                        });
                    }
                    let path = &strokes[index].path;
                    path.move_to(start.x, start.y);
                    path.line_to(end.x, end.y);
                }
                Primitive::Region { points, .. } if points.len() >= 3 => {
                    let path = Path2d::new()?;
                    path.move_to(points[0].x, points[0].y);
                    for point in &points[1..] {
                        path.line_to(point.x, point.y);
                    }
                    path.close_path();
                    operations.push(Operation {
                        path,
                        paint: Paint::Fill(CanvasWindingRule::Evenodd),
                    });
                }
                Primitive::Flash {
                    position, aperture, ..
                } => {
                    aperture::flash(&shapes, *position, aperture)?;
                    has_shapes = true;
                }
                _ => {}
            }
        }
        if has_shapes {
            operations.push(Operation {
                path: shapes,
                paint: Paint::Fill(CanvasWindingRule::Nonzero),
            });
        }
        operations.extend(strokes);
        Ok(Self {
            polarity: polarity(&marks[0]),
            operations,
        })
    }

    fn paint(&self, context: &CanvasRenderingContext2d) -> Result<(), JsValue> {
        context.set_global_composite_operation(match self.polarity {
            PrimitivePolarity::Dark => "source-over",
            PrimitivePolarity::Clear => "destination-out",
        })?;
        for operation in &self.operations {
            match operation.paint {
                Paint::Fill(rule) => context.fill_with_path_2d_and_winding(&operation.path, rule),
                Paint::Stroke(width) => {
                    context.set_line_width(width);
                    context.stroke_with_path(&operation.path);
                }
            }
        }
        Ok(())
    }
}

#[wasm_bindgen]
pub struct GerberArtwork {
    runs: Vec<Run>,
}

#[wasm_bindgen]
impl GerberArtwork {
    #[wasm_bindgen(constructor)]
    pub fn new(primitives: &str) -> Result<Self, JsValue> {
        let marks: Vec<Primitive> = decode(primitives)?;
        let runs = marks
            .chunk_by(|a, b| polarity(a) == polarity(b))
            .map(Run::compile)
            .collect::<Result<_, _>>()?;
        Ok(Self { runs })
    }

    pub fn paint(
        &self,
        context: &CanvasRenderingContext2d,
        color: &str,
        scale: f64,
        offset_x: f64,
        offset_y: f64,
        pixel_ratio: f64,
    ) -> Result<(), JsValue> {
        let canvas = context
            .canvas()
            .ok_or_else(|| JsValue::from_str("Missing fabrication layer canvas"))?;
        context.reset_transform()?;
        context.set_global_composite_operation("source-over")?;
        context.clear_rect(
            0.0,
            0.0,
            f64::from(canvas.width()),
            f64::from(canvas.height()),
        );
        context.set_transform(
            pixel_ratio * scale,
            0.0,
            0.0,
            -pixel_ratio * scale,
            pixel_ratio * offset_x,
            pixel_ratio * offset_y,
        )?;
        context.set_fill_style_str(color);
        context.set_stroke_style_str(color);
        context.set_line_cap("round");
        context.set_line_join("round");
        for run in &self.runs {
            run.paint(context)?;
        }
        context.set_global_composite_operation("source-over")?;
        context.reset_transform()
    }
}
