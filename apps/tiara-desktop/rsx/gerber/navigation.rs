use crate::gerber_render::camera::{gerber_fit, gerber_millimetres, gerber_point, gerber_zoom};
use serde::{Deserialize, Serialize};
use tiara_artwork::{Bounds, Point};
use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;

/// Persist the artwork point at the centre, independent of the current pane size.
#[derive(Clone, Copy, Deserialize, Serialize)]
pub(super) struct Camera {
    center: Point,
    zoom: f64,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Mapping {
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub pixel_ratio: f64,
    width: u32,
    height: u32,
}

impl Mapping {
    pub fn resize(self, canvas: &HtmlCanvasElement) {
        if canvas.width() != self.width || canvas.height() != self.height {
            canvas.set_width(self.width);
            canvas.set_height(self.height);
        }
    }

    fn artwork(self, at: Point) -> Point {
        let coords = gerber_point(self.scale, self.offset_x, self.offset_y, at.x, at.y);
        Point {
            x: coords[0],
            y: coords[1],
        }
    }

    fn zoom(self, fit: f64, factor: f64, at: Point) -> Self {
        let coords = gerber_zoom(
            self.scale,
            self.offset_x,
            self.offset_y,
            fit,
            factor,
            at.x,
            at.y,
        );
        Self {
            scale: coords[0],
            offset_x: coords[1],
            offset_y: coords[2],
            ..self
        }
    }
}

#[derive(Default)]
pub(super) struct Navigation {
    center: Point,
    fit: Option<Mapping>,
    pub mapping: Option<Mapping>,
    pub cursor: Option<Point>,
    drag: Option<(i32, Point)>,
}

fn pixels(length: i32, ratio: f64) -> u32 {
    #[allow(
        clippy::cast_sign_loss,
        clippy::cast_possible_truncation,
        reason = "Canvas dimensions are clamped to unsigned pixels"
    )]
    let value = (f64::from(length) * ratio).round() as u32;
    value
}

impl Navigation {
    pub fn measure(
        &mut self,
        extent: Option<Bounds>,
        canvas: &HtmlCanvasElement,
        pixel_ratio: f64,
        camera: Option<Camera>,
    ) -> Result<(), JsValue> {
        let width = canvas.client_width();
        let height = canvas.client_height();
        self.center = Point {
            x: f64::from(width) / 2.0,
            y: f64::from(height) / 2.0,
        };
        let Some(extent) = extent else {
            self.mapping = None;
            self.fit = None;
            return Ok(());
        };
        let json = serde_json::to_string(&extent)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        self.fit = gerber_fit(&json, f64::from(width), f64::from(height))?.map(|coords| Mapping {
            scale: coords[0],
            offset_x: coords[1],
            offset_y: coords[2],
            pixel_ratio,
            width: pixels(width, pixel_ratio),
            height: pixels(height, pixel_ratio),
        });
        self.mapping = self.fit.map(|fit| {
            let Some(camera) = camera else { return fit };
            let scale = fit.scale * camera.zoom;
            Mapping {
                scale,
                offset_x: camera.center.x.mul_add(-scale, self.center.x),
                offset_y: camera.center.y.mul_add(scale, self.center.y),
                ..fit
            }
        });
        Ok(())
    }

    pub const fn reset(&mut self, camera: &mut Option<Camera>) {
        self.mapping = self.fit;
        *camera = None;
    }

    fn apply(&mut self, camera: &mut Option<Camera>, next: Mapping) {
        if let Some(fit) = self.fit {
            self.mapping = Some(next);
            *camera = Some(Camera {
                center: next.artwork(self.center),
                zoom: next.scale / fit.scale,
            });
        }
    }

    pub fn zoom(&mut self, camera: &mut Option<Camera>, factor: f64, at: Option<Point>) {
        if let (Some(mapping), Some(fit)) = (self.mapping, self.fit) {
            self.apply(
                camera,
                mapping.zoom(fit.scale, factor, at.unwrap_or(self.center)),
            );
        }
    }

    pub fn pan(&mut self, camera: &mut Option<Camera>, by: Point) {
        if let Some(mut mapping) = self.mapping {
            mapping.offset_x += by.x;
            mapping.offset_y += by.y;
            self.apply(camera, mapping);
        }
    }

    pub fn percent(&self) -> String {
        match (self.mapping, self.fit) {
            (Some(mapping), Some(fit)) => {
                format!("{}%", (mapping.scale / fit.scale * 100.0).round())
            }
            _ => "—".into(),
        }
    }

    pub const fn start(&mut self, id: i32, client: Point) {
        self.drag = Some((id, client));
    }

    pub fn track(
        &mut self,
        camera: &mut Option<Camera>,
        id: i32,
        client: Point,
        local: Point,
    ) -> bool {
        let dragging = if let Some((pointer, last)) = self.drag {
            if pointer != id {
                return false;
            }
            self.drag = Some((id, client));
            self.pan(
                camera,
                Point {
                    x: client.x - last.x,
                    y: client.y - last.y,
                },
            );
            true
        } else {
            false
        };
        self.cursor = self.mapping.map(|view| view.artwork(local));
        dragging
    }

    pub const fn leave(&mut self) {
        if self.drag.is_none() {
            self.cursor = None;
        }
    }

    pub const fn end(&mut self, id: Option<i32>) {
        if let (Some(pointer), Some((current, _))) = (id, self.drag)
            && pointer != current
        {
            return;
        }
        self.drag = None;
    }
}

pub(super) fn extent_text(extent: Option<Bounds>) -> String {
    extent.map_or_else(
        || "No artwork".into(),
        |bounds| {
            let width = gerber_millimetres(bounds.max.x - bounds.min.x);
            let height = gerber_millimetres(bounds.max.y - bounds.min.y);
            format!("{width} × {height}")
        },
    )
}

pub(super) fn cursor_text(cursor: Option<Point>) -> String {
    cursor.map_or_else(
        || "X — · Y —".into(),
        |point| {
            let x = gerber_millimetres(point.x);
            let y = gerber_millimetres(point.y);
            format!("X {x} · Y {y}")
        },
    )
}
