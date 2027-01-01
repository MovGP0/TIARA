//! Cached paths survive hiding or resizing the pane. Full-size layer bitmaps
//! are discarded while hidden, and only edited layers rebuild their paths.
use crate::gerber_render::{GerberArtwork, camera::gerber_extent, gerber_color};
use serde::Deserialize;
use tiara_artwork::Bounds;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use super::{Layer, navigation::Mapping};

#[derive(Deserialize)]
struct PrimitiveKind {
    kind: String,
}

struct Artwork {
    source: JsValue,
    paths: GerberArtwork,
    bounds: Option<Bounds>,
    layer: Layer,
    bitmap: Option<Bitmap>,
}

fn field(source: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    js_sys::Reflect::get(source, &key.into())
}

fn json(value: &JsValue) -> Result<String, JsValue> {
    js_sys::JSON::stringify(value).map(String::from)
}

fn decode<T: serde::de::DeserializeOwned>(data: &str) -> Result<T, JsValue> {
    serde_json::from_str(data).map_err(|error| JsValue::from_str(&error.to_string()))
}

impl Artwork {
    fn new(source: JsValue, index: usize) -> Result<Self, JsValue> {
        let geometry = field(&source, "geometry")?;
        let primitives = field(&geometry, "primitives")?.dyn_into::<js_sys::Array>()?;
        let marks = json(&primitives)?;
        let holes = if field(&source, "kind")?.as_string().as_deref() == Some("drill") {
            Some(
                decode::<Vec<PrimitiveKind>>(&marks)?
                    .iter()
                    .filter(|p| p.kind == "flash")
                    .count(),
            )
        } else {
            None
        };
        let bounds = if primitives.length() == 0 {
            None
        } else {
            decode(&json(&field(&geometry, "bounds")?)?)?
        };
        let layer = Layer {
            name: field(&source, "name")?.as_string().unwrap_or_default(),
            color: gerber_color(index),
            function: field(&source, "function")?.as_string(),
            polarity: field(&source, "polarity")?.as_string(),
            slots: holes.map_or(0, |count| primitives.length() as usize - count),
            holes,
        };
        Ok(Self {
            source,
            paths: GerberArtwork::new(&marks)?,
            bounds,
            layer,
            bitmap: None,
        })
    }

    fn rasterize(
        &mut self,
        target: &HtmlCanvasElement,
        mapping: Mapping,
    ) -> Result<&HtmlCanvasElement, JsValue> {
        if self.bitmap.is_none() {
            let document = target
                .owner_document()
                .ok_or_else(|| JsValue::from_str("No Gerber document"))?;
            let canvas = document.create_element("canvas")?.dyn_into()?;
            self.bitmap = Some(Bitmap {
                canvas,
                mapping: None,
            });
        }
        let bitmap = self
            .bitmap
            .as_mut()
            .ok_or_else(|| JsValue::from_str("Missing layer bitmap"))?;
        if bitmap.mapping != Some(mapping) {
            mapping.resize(&bitmap.canvas);
            self.paths.paint(
                &context(&bitmap.canvas)?,
                &self.layer.color,
                mapping.scale,
                mapping.offset_x,
                mapping.offset_y,
                mapping.pixel_ratio,
            )?;
            bitmap.mapping = Some(mapping);
        }
        Ok(&bitmap.canvas)
    }
}

struct Bitmap {
    canvas: HtmlCanvasElement,
    mapping: Option<Mapping>,
}

fn context(canvas: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    Ok(canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("Missing Gerber context"))?
        .dyn_into()?)
}

#[derive(Default)]
pub(super) struct Stack {
    entries: Vec<Artwork>,
    canvas: Option<HtmlCanvasElement>,
}

impl Stack {
    pub fn replace(
        &mut self,
        layers: &js_sys::Array,
    ) -> Result<(Vec<Layer>, Option<Bounds>), JsValue> {
        let mut previous = std::mem::take(&mut self.entries).into_iter();
        for (index, source) in layers.iter().enumerate() {
            let entry = if let Some(old) = previous.next().filter(|old| old.source == source) {
                old
            } else {
                Artwork::new(source, index)?
            };
            self.entries.push(entry);
        }
        let bounds = self
            .entries
            .iter()
            .map(|entry| entry.bounds)
            .collect::<Vec<_>>();
        let input = serde_json::to_string(&bounds)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let extent = decode(&gerber_extent(&input)?)?;
        Ok((
            self.entries
                .iter()
                .map(|entry| entry.layer.clone())
                .collect(),
            extent,
        ))
    }

    pub fn attach(&mut self, canvas: HtmlCanvasElement) {
        self.canvas = Some(canvas);
    }

    pub fn hide(&mut self) {
        for entry in &mut self.entries {
            entry.bitmap = None;
        }
        if let Some(canvas) = self.canvas.take() {
            canvas.set_width(0);
        }
    }

    pub fn paint(
        &mut self,
        mapping: Option<Mapping>,
        visible: &[bool],
        opacity: f64,
    ) -> Result<(), JsValue> {
        let Some(target) = self.canvas.as_ref() else {
            return Ok(());
        };
        let Some(mapping) = mapping else {
            target.set_width(0);
            return Ok(());
        };
        mapping.resize(target);
        let context = context(target)?;
        context.reset_transform()?;
        context.clear_rect(
            0.0,
            0.0,
            f64::from(target.width()),
            f64::from(target.height()),
        );
        context.set_global_alpha(opacity);
        for (entry, &shown) in self.entries.iter_mut().zip(visible) {
            if shown {
                context.draw_image_with_html_canvas_element(
                    entry.rasterize(target, mapping)?,
                    0.0,
                    0.0,
                )?;
            }
        }
        context.set_global_alpha(1.0);
        Ok(())
    }
}
