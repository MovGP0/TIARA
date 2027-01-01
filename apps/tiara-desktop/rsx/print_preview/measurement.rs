//! Inspect painted SVG geometry only after the nested drawings have mounted.
//! Part bounds are supplied by the same native font probes as the schematic.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;
use web_sys::{Element, SvgGraphicsElement};

#[derive(Deserialize)]
struct Frame {
    id: i64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
pub(super) struct Document {
    grid: f64,
    pictures: Vec<Frame>,
    blocks: Vec<Frame>,
    #[serde(skip)]
    parts: HashMap<i64, Bounds>,
}

#[derive(Serialize)]
pub(super) struct Measurement {
    id: i64,
    bounds: Bounds,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct Bounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

impl Bounds {
    const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        }
    }

    const fn scale(self, grid: f64) -> Self {
        Self {
            left: self.left * grid,
            top: self.top * grid,
            right: self.right * grid,
            bottom: self.bottom * grid,
        }
    }

    const fn include(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }

    const fn padded(self, pad: f64) -> Self {
        Self {
            left: self.left - pad,
            top: self.top - pad,
            right: self.right + pad,
            bottom: self.bottom + pad,
        }
    }
}

fn inspect(
    svg: &Element,
    attribute: &str,
    mut visit: impl FnMut(i64, &Element, Bounds),
) -> Result<(), JsValue> {
    let list = svg.query_selector_all(&format!("[{attribute}]"))?;
    for index in 0..list.length() {
        let Some(node) = list.item(index) else {
            continue;
        };
        let element: SvgGraphicsElement = node.dyn_into()?;
        let Some(id) = element
            .get_attribute(attribute)
            .and_then(|v| v.parse().ok())
        else {
            continue;
        };
        let rect = element.get_b_box()?;
        visit(
            id,
            &element,
            Bounds::new(
                rect.x().into(),
                rect.y().into(),
                rect.width().into(),
                rect.height().into(),
            ),
        );
    }
    Ok(())
}

pub(super) enum Readiness {
    Waiting,
    Ready,
    Error(String),
}

impl Document {
    pub(super) fn set_part(&mut self, id: i64, bounds: Bounds) {
        self.parts.insert(id, bounds);
    }

    pub(super) fn readiness(&self, svg: &Element) -> Result<Readiness, JsValue> {
        if svg.query_selector("[data-print-mounted]")?.is_none() {
            return Ok(Readiness::Waiting);
        }
        for attribute in ["data-equation-error", "data-print-picture-error"] {
            if let Some(message) = svg
                .query_selector(&format!("[{attribute}]"))?
                .and_then(|node| node.get_attribute(attribute))
                .filter(|msg| !msg.is_empty())
            {
                return Ok(Readiness::Error(message));
            }
        }
        if svg.query_selector(r#"[data-native-text][visibility="hidden"], [data-equation-text][visibility="hidden"]"#)?.is_some()
            || svg.query_selector_all(r#"[data-print-picture-state="ready"]"#)?.length() as usize != self.pictures.len()
        {
            return Ok(Readiness::Waiting);
        }
        Ok(Readiness::Ready)
    }

    pub(super) fn measure(&self, svg: &Element) -> Result<Vec<Measurement>, JsValue> {
        let frames: HashMap<_, _> = self
            .pictures
            .iter()
            .chain(&self.blocks)
            .map(|frame| {
                (
                    frame.id,
                    Bounds::new(frame.x, frame.y, frame.width, frame.height),
                )
            })
            .collect();
        let mut measured = Vec::new();
        inspect(svg, "data-print-item", |id, element, drawn| {
            let frame = frames.get(&id);
            let mut bounds = frame
                .or_else(|| self.parts.get(&id))
                .map_or(drawn, |source| source.scale(self.grid));
            // An empty picture group has a nominal browser box at the origin.
            // Preserve the fractional frame coordinates instead.
            if frame.is_none() || drawn.right > drawn.left || drawn.bottom > drawn.top {
                bounds.include(drawn);
            }
            let pad = element
                .get_attribute("data-print-pad")
                .and_then(|value| value.parse().ok())
                .unwrap_or(1.0);
            measured.push(Measurement {
                id,
                bounds: bounds.padded(pad),
            });
        })?;
        let mut owners: HashMap<_, _> = measured
            .iter_mut()
            .map(|item| (item.id, &mut item.bounds))
            .collect();
        inspect(svg, "data-label-owner", |owner, _, drawn| {
            if let Some(bounds) = owners.get_mut(&owner) {
                bounds.include(drawn.padded(2.0));
            }
        })?;
        Ok(measured)
    }
}
