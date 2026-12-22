//! Screen-space vector strokes retain their endpoints at every camera scale.

use super::drawing_surface::Surface;
use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::graphics::geometry::path::arc::Elliptical;
use iced::widget::canvas::{Frame, Path};
use iced::{Color, Point, Rectangle, Size, Vector};
use tiara_core::schematic_document::ShapeKind;

use super::view_transform::ViewTransform;

pub enum Drawing {
    Path(Primitive),
    Raster(super::raster::Raster),
    NativeShape(super::native_shape::ShapeDrawing),
    NativePolygon(super::native_shape::PolygonDrawing),
    NativeText(super::native_text::TextDrawing),
}

impl Drawing {
    pub fn paint(&self, frame: &mut impl Surface, bounds: Rectangle, transform: ViewTransform) {
        match self {
            Self::Path(path) => path.paint(frame, bounds, transform),
            Self::Raster(raster) => raster.paint(frame, bounds, transform),
            Self::NativeShape(shape) => shape.paint(frame, bounds, transform),
            Self::NativePolygon(polygon) => polygon.paint(frame, bounds, transform),
            Self::NativeText(text) => text.paint(frame, bounds, transform),
        }
    }
    pub fn bounds(&self) -> Rectangle {
        match self {
            Self::Path(path) => path.bounds(),
            Self::Raster(raster) => raster.bounds(),
            Self::NativeShape(shape) => shape.bounds(),
            Self::NativePolygon(polygon) => polygon.bounds(),
            Self::NativeText(text) => text.bounds(),
        }
    }

    pub fn translate(&mut self, by: Vector) {
        match self {
            Self::Path(path) => {
                path.from = path.from + by;
                path.to = path.to + by;
            }
            Self::Raster(raster) => raster.origin = raster.origin + by,
            Self::NativeShape(shape) => shape.translate(by),
            Self::NativePolygon(polygon) => polygon.translate(by),
            Self::NativeText(text) => text.at = text.at + by,
        }
    }

    pub fn draw_all(
        primitives: &[Self],
        renderer: &mut iced::Renderer,
        bounds: Rectangle,
        transform: ViewTransform,
    ) {
        // The software backend does not transform geometry clip bounds.
        let mut frame = Frame::new(
            renderer,
            Size::new(bounds.x + bounds.width, bounds.y + bounds.height),
        );
        for primitive in primitives {
            primitive.paint(&mut frame, bounds, transform);
        }
        renderer.draw_geometry(frame.into_geometry());
    }
}

pub struct Primitive {
    pub kind: ShapeKind,
    pub from: Point,
    pub to: Point,
    pub color: Color,
    pub filled: bool,
}

impl Primitive {
    pub fn bounds(&self) -> Rectangle {
        let padding = if self.kind == ShapeKind::ArrowLinear {
            10.0
        } else {
            1.0
        };
        Rectangle {
            x: self.from.x.min(self.to.x) - padding,
            y: self.from.y.min(self.to.y) - padding,
            width: (self.to.x - self.from.x).abs() + padding + padding,
            height: (self.to.y - self.from.y).abs() + padding + padding,
        }
    }

    fn paint(&self, frame: &mut impl Surface, bounds: Rectangle, transform: ViewTransform) {
        let origin = Vector::new(bounds.x, bounds.y);
        let from = transform.project(self.from) + origin;
        let to = transform.project(self.to) + origin;
        let top = Point::new(from.x.min(to.x), from.y.min(to.y));
        let size = Size::new((to.x - from.x).abs(), (to.y - from.y).abs());
        let width = (1.5 * transform.scale).max(0.75);
        let path = Path::new(|builder| match self.kind {
            ShapeKind::Rectangle => builder.rectangle(top, size),
            ShapeKind::Ellipse => {
                let center = top + Vector::new(size.width / 2.0, size.height / 2.0);
                builder.ellipse(Elliptical {
                    center,
                    radii: Vector::new(size.width / 2.0, size.height / 2.0),
                    rotation: iced::Radians(0.0),
                    start_angle: iced::Radians(0.0),
                    end_angle: iced::Radians(std::f32::consts::TAU),
                });
                builder.close();
            }
            _ => {
                draw_segment(frame, from, to, width, self.color);
                if self.kind == ShapeKind::ArrowLinear {
                    let delta = to - from;
                    let length = from.distance(to);
                    if length > 0.0 {
                        let direction = delta * (1.0 / length);
                        let normal = Vector::new(-direction.y, direction.x);
                        let head = (8.0 * transform.scale).min(length);
                        draw_segment(
                            frame,
                            to - direction * head + normal * head * 0.5,
                            to,
                            width,
                            self.color,
                        );
                        draw_segment(
                            frame,
                            to,
                            to - direction * head - normal * head * 0.5,
                            width,
                            self.color,
                        );
                    }
                }
            }
        });
        // A minimum screen stroke keeps subpixel wires visible. Only the
        // stroke changes; the camera alone determines geometry and hit tests.
        if self.filled {
            frame.fill(&path, self.color);
        } else if matches!(self.kind, ShapeKind::Rectangle | ShapeKind::Ellipse) {
            frame.stroke_path(&path, self.color, width, false);
        }
    }
}

pub(super) fn draw_segment(
    frame: &mut impl Surface,
    from: Point,
    to: Point,
    width: f32,
    color: Color,
) {
    let length = from.distance(to);
    if length > 0.0 {
        let direction = (to - from) * (1.0 / length);
        let normal = Vector::new(-direction.y, direction.x) * (width / 2.0);
        let path = Path::new(|builder| {
            builder.move_to(from + normal);
            builder.line_to(to + normal);
            builder.line_to(to - normal);
            builder.line_to(from - normal);
            builder.close();
        });
        // The software backend culls a horizontal/vertical stroke using its
        // zero-area centerline bounds. A filled outline has correct bounds.
        frame.fill(&path, color);
    }
    frame.fill(&Path::circle(from, width / 2.0), color);
    frame.fill(&Path::circle(to, width / 2.0), color);
}
