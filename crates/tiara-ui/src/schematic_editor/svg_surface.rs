//! SVG output for the same paths the canvas draws. Glyph outlines are made
//! at runtime; no font file or installation resource is embedded in TIARA.

use std::fmt::Write as _;

use iced::advanced::graphics::geometry::path::lyon_path::Event;
use iced::widget::canvas::{Path, Text};
use iced::{Color, Font, Point, Rectangle, Vector};
use tiara_core::schematic_drawing::{Bounds, PrintItem};

use super::drawing_surface::Surface;
use super::view_transform::ViewTransform;

#[derive(Default)]
pub struct SvgSurface {
    pub svg: String,
    pub bounds: Option<Bounds>,
}

impl SvgSurface {
    pub fn include(&mut self, bounds: Bounds) {
        self.bounds = Some(
            self.bounds
                .map_or(bounds, |previous| previous.union(bounds)),
        );
    }

    pub fn drawing(&mut self, drawing: &super::primitive::Drawing, scale: f32) {
        let kind = match drawing {
            super::primitive::Drawing::Path(_) => "path",
            super::primitive::Drawing::NativeShape(_) => "native-shape",
            super::primitive::Drawing::NativePolygon(_) => "native-polygon",
            super::primitive::Drawing::NativeText(text) => {
                let _ = write!(
                    self.svg,
                    "<g data-print-native-text=\"{}\">",
                    escaped(&text.text)
                );
                "native-text"
            }
            super::primitive::Drawing::Raster(_) => "picture",
        };
        let _ = write!(self.svg, "<g data-print-primitive=\"{kind}\">");
        let bounds = drawing.bounds();
        self.include(Bounds {
            left: bounds.x * scale,
            top: bounds.y * scale,
            right: (bounds.x + bounds.width) * scale,
            bottom: (bounds.y + bounds.height) * scale,
        });
        drawing.paint(
            self,
            Rectangle::default(),
            ViewTransform {
                scale,
                translation: Vector::ZERO,
            },
        );
        self.svg.push_str("</g>");
        if matches!(drawing, super::primitive::Drawing::NativeText(_)) {
            self.svg.push_str("</g>");
        }
    }

    pub fn raw(&mut self, svg: &str, bounds: Bounds) {
        self.svg.push_str(svg);
        self.include(bounds);
    }

    pub fn text(&mut self, text: &str, at: Point, size: f32) {
        let _ = write!(self.svg, "<g><title>{}</title>", escaped(text));
        for (line, content) in text.lines().enumerate() {
            #[allow(
                clippy::cast_precision_loss,
                reason = "line indexes are bounded by the document string length"
            )]
            let offset = line as f32 * size * 1.2;
            Text {
                content: content.to_owned(),
                position: at + Vector::new(0.0, offset),
                font: Font::DEFAULT,
                color: Color::BLACK,
                size: iced::Pixels(size),
                shaping: iced::advanced::text::Shaping::Advanced,
                ..Text::default()
            }
            .draw_with(|path, color| self.fill(&path, color));
        }
        self.svg.push_str("</g>");
    }

    pub fn finish(self) -> PrintItem {
        PrintItem {
            svg: self.svg,
            bounds: self.bounds.unwrap_or(Bounds {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            }),
        }
    }

    fn path(&mut self, path: &Path, color: Color, width: Option<f32>, cosmetic: bool) {
        let mut data = String::new();
        let mut bounds: Option<Bounds> = None;
        let mut include = |x, y| {
            let point = Bounds {
                left: x,
                top: y,
                right: x,
                bottom: y,
            };
            bounds = Some(bounds.map_or(point, |bounds| bounds.union(point)));
        };
        for event in path.raw() {
            match event {
                Event::Begin { at } => {
                    let _ = write!(data, "M{} {}", at.x, at.y);
                    include(at.x, at.y);
                }
                Event::Line { to, .. } => {
                    let _ = write!(data, "L{} {}", to.x, to.y);
                    include(to.x, to.y);
                }
                Event::Quadratic { ctrl, to, .. } => {
                    let _ = write!(data, "Q{} {} {} {}", ctrl.x, ctrl.y, to.x, to.y);
                    include(ctrl.x, ctrl.y);
                    include(to.x, to.y);
                }
                Event::Cubic {
                    ctrl1, ctrl2, to, ..
                } => {
                    let _ = write!(
                        data,
                        "C{} {} {} {} {} {}",
                        ctrl1.x, ctrl1.y, ctrl2.x, ctrl2.y, to.x, to.y
                    );
                    include(ctrl1.x, ctrl1.y);
                    include(ctrl2.x, ctrl2.y);
                    include(to.x, to.y);
                }
                Event::End { close: true, .. } => data.push('Z'),
                Event::End { close: false, .. } => {}
            }
        }
        let Some(bounds) = bounds else {
            return;
        };
        self.include(bounds.grow(width.unwrap_or(0.0) / 2.0));
        let [r, g, b, a] = color.into_rgba8();
        let opacity = f32::from(a) / 255.0;
        if let Some(width) = width {
            let effect = if cosmetic {
                " vector-effect=\"non-scaling-stroke\""
            } else {
                ""
            };
            let _ = write!(
                self.svg,
                "<path d=\"{data}\" fill=\"none\" stroke=\"rgb({r},{g},{b})\" stroke-opacity=\"{opacity}\" stroke-width=\"{width}\"{effect}/>"
            );
        } else {
            let _ = write!(
                self.svg,
                "<path d=\"{data}\" fill=\"rgb({r},{g},{b})\" fill-opacity=\"{opacity}\"/>"
            );
        }
    }
}

impl Surface for SvgSurface {
    fn fill(&mut self, path: &Path, color: Color) {
        self.path(path, color, None, false);
    }
    fn stroke_path(&mut self, path: &Path, color: Color, width: f32, cosmetic: bool) {
        self.path(path, color, Some(width), cosmetic);
    }
}

pub fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
