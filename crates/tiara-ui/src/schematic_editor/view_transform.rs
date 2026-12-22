//! A camera maps base drawing pixels to local viewport pixels and back.

use iced::{Point, Rectangle, Size, Transformation, Vector};

pub const MARGIN: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewTransform {
    pub scale: f32,
    pub translation: Vector,
}

impl ViewTransform {
    pub const fn project(self, at: Point) -> Point {
        Point::new(
            at.x.mul_add(self.scale, self.translation.x),
            at.y.mul_add(self.scale, self.translation.y),
        )
    }

    pub fn inverse(self, at: Point) -> Point {
        Point::new(
            (at.x - self.translation.x) / self.scale,
            (at.y - self.translation.y) / self.scale,
        )
    }

    pub fn matrix(self, position: Point) -> Transformation {
        // Child layouts already include their parent's unscaled position.
        Transformation::translate(
            position.x.mul_add(1.0 - self.scale, self.translation.x),
            position.y.mul_add(1.0 - self.scale, self.translation.y),
        ) * Transformation::scale(self.scale)
    }

    pub fn visible(self, size: Size) -> Rectangle {
        Rectangle::new(
            self.inverse(Point::ORIGIN),
            Size::new(size.width / self.scale, size.height / self.scale),
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub zoom: &'static str,
    pub origin: Vector,
    pub offset: Vector,
    pub window_scale: Option<f32>,
    pub page: Size,
}

impl Camera {
    pub fn resolve(self, size: Size, contents: Rectangle) -> ViewTransform {
        match self.zoom {
            "All" if contents.width > 0.0 || contents.height > 0.0 => fit(size, contents, false),
            "P. Width" => fit(size, Rectangle::with_size(self.page), true),
            "Whole P." => fit(size, Rectangle::with_size(self.page), false),
            _ => {
                let scale = self
                    .window_scale
                    .unwrap_or_else(|| super::zoom::scale(self.zoom))
                    .max(0.000_001);
                ViewTransform {
                    scale,
                    translation: Vector::new(
                        (-self.origin.x).mul_add(scale, MARGIN + self.offset.x),
                        (-self.origin.y).mul_add(scale, MARGIN + self.offset.y),
                    ),
                }
            }
        }
    }
}

pub fn fit(size: Size, bounds: Rectangle, width_only: bool) -> ViewTransform {
    let available = Size::new(
        (size.width - MARGIN - MARGIN).max(1.0),
        (size.height - MARGIN - MARGIN).max(1.0),
    );
    let across = available.width / bounds.width.max(1.0);
    let down = available.height / bounds.height.max(1.0);
    let scale = if width_only { across } else { across.min(down) }.max(0.000_001);
    ViewTransform {
        scale,
        translation: Vector::new(
            (bounds.x + bounds.width / 2.0).mul_add(-scale, size.width / 2.0),
            if width_only {
                bounds.y.mul_add(-scale, MARGIN)
            } else {
                (bounds.y + bounds.height / 2.0).mul_add(-scale, size.height / 2.0)
            },
        ),
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "screen drawing uses f32; circuit grid coordinates fit its useful range"
)]
pub const fn pixels(units: i32) -> f32 {
    units as f32 * super::GRID_STEP
}

#[allow(
    clippy::cast_precision_loss,
    reason = "visible drawing spans use f32 screen coordinates"
)]
pub const fn span(units: u32) -> f32 {
    units as f32 * super::GRID_STEP
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "round snaps to the grid and the cast saturates at the integer limits"
)]
pub fn grid_point(at: Point) -> tiara_core::schematic_document::Point {
    tiara_core::schematic_document::Point::new(
        (at.x / super::GRID_STEP).round() as i32,
        (at.y / super::GRID_STEP).round() as i32,
    )
}
