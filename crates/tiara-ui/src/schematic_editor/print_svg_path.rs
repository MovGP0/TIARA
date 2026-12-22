//! Paths used by generated print SVG, plus filled stroke outlines. Filled
//! outlines also avoid software-backend culling of zero-area centerlines.

use iced::Point;
use iced::widget::canvas::{LineCap, LineJoin, Path};
use svgtypes::PathSegment as Segment;

#[allow(
    clippy::cast_possible_truncation,
    reason = "generated SVG coordinates originate in the renderer's finite f32 range"
)]
pub fn parse(data: &str) -> Result<Path, String> {
    let segments = svgtypes::PathParser::from(data)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    for segment in &segments {
        if matches!(
            segment,
            Segment::SmoothCurveTo { .. }
                | Segment::SmoothQuadratic { .. }
                | Segment::EllipticalArc { .. }
        ) {
            return Err("Unsupported print SVG path command.".into());
        }
    }
    Ok(Path::new(|builder| {
        let mut at = Point::ORIGIN;
        let mut start = at;
        for segment in segments {
            let resolve = |abs: bool, x: f64, y: f64| {
                if abs {
                    Point::new(x as f32, y as f32)
                } else {
                    Point::new(x as f32 + at.x, y as f32 + at.y)
                }
            };
            match segment {
                Segment::MoveTo { abs, x, y } => {
                    at = resolve(abs, x, y);
                    start = at;
                    builder.move_to(at);
                }
                Segment::LineTo { abs, x, y } => {
                    at = resolve(abs, x, y);
                    builder.line_to(at);
                }
                Segment::HorizontalLineTo { abs, x } => {
                    at.x = if abs { x as f32 } else { at.x + x as f32 };
                    builder.line_to(at);
                }
                Segment::VerticalLineTo { abs, y } => {
                    at.y = if abs { y as f32 } else { at.y + y as f32 };
                    builder.line_to(at);
                }
                Segment::CurveTo {
                    abs,
                    x1,
                    y1,
                    x2,
                    y2,
                    x,
                    y,
                } => {
                    let c1 = resolve(abs, x1, y1);
                    let c2 = resolve(abs, x2, y2);
                    at = resolve(abs, x, y);
                    builder.bezier_curve_to(c1, c2, at);
                }
                Segment::Quadratic { abs, x1, y1, x, y } => {
                    let control = resolve(abs, x1, y1);
                    at = resolve(abs, x, y);
                    builder.quadratic_curve_to(control, at);
                }
                Segment::ClosePath { .. } => {
                    builder.close();
                    at = start;
                }
                _ => {}
            }
        }
    }))
}

pub fn outline(path: &Path, width: f32, cap: LineCap, join: LineJoin) -> Option<Path> {
    use iced::advanced::graphics::geometry::path::lyon_path::Event;
    let mut builder = tiny_skia::PathBuilder::new();
    for event in path.raw() {
        match event {
            Event::Begin { at } => builder.move_to(at.x, at.y),
            Event::Line { to, .. } => builder.line_to(to.x, to.y),
            Event::Quadratic { ctrl, to, .. } => builder.quad_to(ctrl.x, ctrl.y, to.x, to.y),
            Event::Cubic {
                ctrl1, ctrl2, to, ..
            } => builder.cubic_to(ctrl1.x, ctrl1.y, ctrl2.x, ctrl2.y, to.x, to.y),
            Event::End { close: true, .. } => builder.close(),
            Event::End { close: false, .. } => {}
        }
    }
    let stroke = tiny_skia::Stroke {
        width,
        line_cap: match cap {
            LineCap::Butt => tiny_skia::LineCap::Butt,
            LineCap::Round => tiny_skia::LineCap::Round,
            LineCap::Square => tiny_skia::LineCap::Square,
        },
        line_join: match join {
            LineJoin::Miter => tiny_skia::LineJoin::Miter,
            LineJoin::Round => tiny_skia::LineJoin::Round,
            LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
        },
        ..tiny_skia::Stroke::default()
    };
    let outline = builder.finish()?.stroke(&stroke, 4.0)?;
    Some(Path::new(|builder| {
        for segment in outline.segments() {
            match segment {
                tiny_skia::PathSegment::MoveTo(at) => builder.move_to(Point::new(at.x, at.y)),
                tiny_skia::PathSegment::LineTo(to) => builder.line_to(Point::new(to.x, to.y)),
                tiny_skia::PathSegment::QuadTo(ctrl, to) => {
                    builder.quadratic_curve_to(Point::new(ctrl.x, ctrl.y), Point::new(to.x, to.y));
                }
                tiny_skia::PathSegment::CubicTo(c1, c2, to) => builder.bezier_curve_to(
                    Point::new(c1.x, c1.y),
                    Point::new(c2.x, c2.y),
                    Point::new(to.x, to.y),
                ),
                tiny_skia::PathSegment::Close => builder.close(),
            }
        }
    }))
}
