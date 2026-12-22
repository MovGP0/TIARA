//! Native DDB shapes. A quarter arc keeps its transformed center; rebuilding
//! that center from rotated endpoints would select the wrong quarter.

use iced::advanced::graphics::geometry::path::arc::Elliptical;
use iced::widget::canvas::Path;
use iced::{Color, Point, Rectangle, Size, Vector};
use tiara_core::ddb_device::Place;
use tiara_core::ddb_graphics::{Shape, ShapeMode};

use super::drawing_surface::Surface;
use super::view_transform::ViewTransform;

pub struct PolygonDrawing {
    pub points: Vec<Point>,
    pub stroke: Color,
    pub fill: Option<Color>,
    pub width: f32,
}

impl PolygonDrawing {
    pub fn new(
        polygon: &tiara_core::ddb_graphics::Polygon,
        scale: f32,
        transform: impl Fn(Place) -> Point,
    ) -> Self {
        Self {
            points: polygon.points.iter().copied().map(transform).collect(),
            stroke: Color::from_rgb8(polygon.stroke[0], polygon.stroke[1], polygon.stroke[2]),
            fill: polygon
                .fill
                .map(|color| Color::from_rgb8(color[0], color[1], color[2])),
            width: f32::from(polygon.width) * scale,
        }
    }

    pub fn bounds(&self) -> Rectangle {
        let padding = (self.width / 2.0).max(1.0);
        let first = self.points.first().copied().unwrap_or(Point::ORIGIN);
        let (left, top, right, bottom) = self.points.iter().fold(
            (first.x, first.y, first.x, first.y),
            |(left, top, right, bottom), point| {
                (
                    left.min(point.x),
                    top.min(point.y),
                    right.max(point.x),
                    bottom.max(point.y),
                )
            },
        );
        Rectangle {
            x: left - padding,
            y: top - padding,
            width: 2.0_f32.mul_add(padding, right - left),
            height: 2.0_f32.mul_add(padding, bottom - top),
        }
    }

    pub fn translate(&mut self, by: Vector) {
        for point in &mut self.points {
            *point = *point + by;
        }
    }

    pub fn paint(&self, frame: &mut impl Surface, bounds: Rectangle, transform: ViewTransform) {
        let offset = Vector::new(bounds.x, bounds.y);
        let path = Path::new(|builder| {
            if let Some(first) = self.points.first() {
                builder.move_to(transform.project(*first) + offset);
                for point in self.points.iter().skip(1) {
                    builder.line_to(transform.project(*point) + offset);
                }
                builder.close();
            }
        });
        if let Some(fill) = self.fill {
            frame.fill(&path, fill);
        }
        let width = if self.width > 0.0 {
            (self.width * transform.scale).max(0.75)
        } else {
            1.0
        };
        frame.stroke_path(&path, self.stroke, width, self.width <= 0.0);
    }
}

pub struct ShapeDrawing {
    pub mode: ShapeMode,
    pub from: Point,
    pub to: Point,
    pub center: Point,
    pub stroke: Color,
    pub fill: Option<Color>,
    pub width: f32,
}

impl ShapeDrawing {
    pub fn new(shape: &Shape, scale: f32, transform: impl Fn(Place) -> Point) -> Self {
        Self {
            mode: shape.mode,
            from: transform(shape.from),
            to: transform(shape.to),
            center: transform(Place {
                x: shape.from.x,
                y: shape.to.y,
            }),
            stroke: Color::from_rgb8(shape.stroke[0], shape.stroke[1], shape.stroke[2]),
            fill: shape
                .fill
                .map(|color| Color::from_rgb8(color[0], color[1], color[2])),
            width: f32::from(shape.width) * scale,
        }
    }

    pub fn bounds(&self) -> Rectangle {
        let padding = (self.width / 2.0).max(1.0);
        Rectangle {
            x: self.from.x.min(self.to.x) - padding,
            y: self.from.y.min(self.to.y) - padding,
            width: 2.0_f32.mul_add(padding, (self.to.x - self.from.x).abs()),
            height: 2.0_f32.mul_add(padding, (self.to.y - self.from.y).abs()),
        }
    }

    pub fn translate(&mut self, by: Vector) {
        self.from = self.from + by;
        self.to = self.to + by;
        self.center = self.center + by;
    }

    pub fn paint(&self, frame: &mut impl Surface, bounds: Rectangle, transform: ViewTransform) {
        let offset = Vector::new(bounds.x, bounds.y);
        let from = transform.project(self.from) + offset;
        let to = transform.project(self.to) + offset;
        let top = Point::new(from.x.min(to.x), from.y.min(to.y));
        let size = Size::new((to.x - from.x).abs(), (to.y - from.y).abs());
        let width = if self.width > 0.0 {
            (self.width * transform.scale).max(0.75)
        } else {
            1.0
        };
        if size.width < f32::EPSILON || size.height < f32::EPSILON {
            super::primitive::draw_segment(frame, from, to, width, self.stroke);
            return;
        }
        let center = transform.project(self.center) + offset;
        let path = Path::new(|builder| match self.mode {
            ShapeMode::Rectangle => builder.rectangle(top, size),
            ShapeMode::Ellipse => {
                builder.ellipse(Elliptical {
                    center: top + Vector::new(size.width / 2.0, size.height / 2.0),
                    radii: Vector::new(size.width / 2.0, size.height / 2.0),
                    rotation: iced::Radians(0.0),
                    start_angle: iced::Radians(0.0),
                    end_angle: iced::Radians(std::f32::consts::TAU),
                });
                builder.close();
            }
            ShapeMode::QuarterArc => builder.ellipse(quarter(from, to, center)),
        });
        if let Some(color) = self.fill {
            if self.mode == ShapeMode::QuarterArc {
                let sector = Path::new(|builder| {
                    builder.ellipse(quarter(from, to, center));
                    builder.line_to(center);
                    builder.close();
                });
                frame.fill(&sector, color);
            } else {
                frame.fill(&path, color);
            }
        }
        frame.stroke_path(&path, self.stroke, width, self.width <= 0.0);
    }
}

fn quarter(from: Point, to: Point, center: Point) -> Elliptical {
    let a = from - center;
    let b = to - center;
    let radii = Vector::new(a.x.abs().max(b.x.abs()), a.y.abs().max(b.y.abs()));
    let start = (a.y / radii.y).atan2(a.x / radii.x);
    let sign = a.x.mul_add(b.y, -a.y * b.x).signum();
    Elliptical {
        center,
        radii,
        rotation: iced::Radians(0.0),
        start_angle: iced::Radians(start),
        end_angle: iced::Radians(sign.mul_add(std::f32::consts::FRAC_PI_2, start)),
    }
}
