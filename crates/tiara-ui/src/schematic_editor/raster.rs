//! Native picture pixels, rendered as lossless runs of source rectangles.
//! These are document images, never application icon replacements.

use super::drawing_surface::Surface;
use super::view_transform::ViewTransform;
use iced::widget::canvas::Path;
use iced::{Color, Point, Rectangle, Vector};
use tiara_core::ddb_picture::Picture;

pub struct Raster {
    pub picture: Picture,
    pub origin: Point,
    pub across: Vector,
    pub down: Vector,
    pub tint: Color,
}

impl Raster {
    pub fn bounds(&self) -> Rectangle {
        let across = self.across * screen(self.picture.width);
        let down = self.down * screen(self.picture.height);
        let points = [
            self.origin,
            self.origin + across,
            self.origin + down,
            self.origin + across + down,
        ];
        let left = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
        let top = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        let right = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
        let bottom = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        Rectangle {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        }
    }

    pub fn paint(&self, frame: &mut impl Surface, bounds: Rectangle, transform: ViewTransform) {
        let offset = Vector::new(bounds.x, bounds.y);
        for run in self.picture.runs.iter() {
            let at = self.origin + self.across * screen(run.x) + self.down * screen(run.y);
            let across = self.across * screen(run.width);
            let down = self.down * screen(run.height);
            let points = [at, at + across, at + across + down, at + down];
            let path = Path::new(|builder| {
                builder.move_to(transform.project(points[0]) + offset);
                for point in &points[1..] {
                    builder.line_to(transform.project(*point) + offset);
                }
                builder.close();
            });
            let color = if self.picture.monochrome {
                Color {
                    a: self.tint.a * (1.0 - f32::from(run.rgb[0]) / 255.0),
                    ..self.tint
                }
            } else {
                Color::from_rgb8(run.rgb[0], run.rgb[1], run.rgb[2])
            };
            // Pixel runs avoid the generic software image pipeline's double
            // display scaling. No contour is traced and no pixel is invented.
            frame.fill(&path, color);
        }
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "source image coordinates use f32 in the renderer"
)]
const fn screen(value: u32) -> f32 {
    value as f32
}
