//! The generated print SVG consumed as vector paths. This keeps cosmetic
//! strokes in viewport units; the generic image backend drops vector-effect.
//! It is a reader for TIARA's generated format, not a general SVG browser.

use std::str::FromStr;

use iced::advanced::graphics::geometry::path::arc::Elliptical;
use iced::advanced::graphics::geometry::path::lyon_path::math::Transform;
use iced::widget::canvas::{self, Frame, Geometry, LineCap, LineJoin, Path};
use iced::{Color, Element, Point, Rectangle, Size, Theme, Vector};
use xmltree::Element as Xml;

#[derive(Clone, Copy)]
struct Style {
    transform: Transform,
    fill: Option<Color>,
    stroke: Option<Color>,
    width: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    opacity: f32,
    cap: LineCap,
    join: LineJoin,
    cosmetic: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            transform: Transform::identity(),
            fill: Some(Color::BLACK),
            stroke: None,
            width: 1.0,
            fill_opacity: 1.0,
            stroke_opacity: 1.0,
            opacity: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            cosmetic: false,
        }
    }
}

struct Operation {
    path: Path,
    fill: Option<Color>,
    stroke: Option<Color>,
    width: f32,
    cosmetic: bool,
    cap: LineCap,
    join: LineJoin,
}

pub struct Preview {
    view: Rectangle,
    operations: Vec<Operation>,
}

impl Preview {
    pub fn new(svg: &str) -> Result<Self, String> {
        let root = Xml::parse(svg.as_bytes()).map_err(|error| error.to_string())?;
        if root.name != "svg" {
            return Err("Print SVG root is missing.".into());
        }
        let view = root
            .attributes
            .get("viewBox")
            .ok_or("Print SVG viewBox is missing.")?;
        let numbers = svgtypes::NumberListParser::from(view.as_str())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        if numbers.len() != 4
            || numbers
                .iter()
                .any(|value| !value.is_finite() || value.abs() > f64::from(f32::MAX))
            || numbers[2] <= 0.0
            || numbers[3] <= 0.0
        {
            return Err("Print SVG viewBox is invalid.".into());
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "viewBox numbers are checked for the f32 range"
        )]
        let view = Rectangle {
            x: numbers[0] as f32,
            y: numbers[1] as f32,
            width: numbers[2] as f32,
            height: numbers[3] as f32,
        };
        let mut result = Self {
            view,
            operations: Vec::new(),
        };
        result.read(&root, Style::default())?;
        Ok(result)
    }

    fn read(&mut self, node: &Xml, parent: Style) -> Result<(), String> {
        if matches!(node.name.as_str(), "title" | "desc" | "metadata") {
            return Ok(());
        }
        let style = parent.with(node)?;
        match node.name.as_str() {
            "svg" | "g" => {
                if style.opacity < 1.0 {
                    return Err("Print SVG group opacity is unsupported.".into());
                }
                for child in &node.children {
                    if let xmltree::XMLNode::Element(child) = child {
                        if child.name == "svg" {
                            return Err("Nested print SVG viewports are unsupported.".into());
                        }
                        self.read(child, style)?;
                    }
                }
            }
            "path" => self.push(
                &super::print_svg_path::parse(
                    node.attributes
                        .get("d")
                        .ok_or("Print SVG path data is missing.")?,
                )?,
                style,
            )?,
            "circle" => {
                let radius = number(node, "r", 0.0)?;
                if radius < 0.0 {
                    return Err("Print SVG circle radius is negative.".into());
                }
                self.push(
                    &Path::circle(
                        Point::new(number(node, "cx", 0.0)?, number(node, "cy", 0.0)?),
                        radius,
                    ),
                    style,
                )?;
            }
            "rect" => {
                if node.attributes.contains_key("rx") || node.attributes.contains_key("ry") {
                    return Err("Rounded print SVG rectangles are unsupported.".into());
                }
                let width = length(node, "width", self.view.width)?;
                let height = length(node, "height", self.view.height)?;
                self.push(
                    &Path::rectangle(
                        Point::new(number(node, "x", 0.0)?, number(node, "y", 0.0)?),
                        Size::new(width, height),
                    ),
                    style,
                )?;
            }
            "ellipse" => {
                let center = Point::new(number(node, "cx", 0.0)?, number(node, "cy", 0.0)?);
                let radii = Vector::new(number(node, "rx", 0.0)?, number(node, "ry", 0.0)?);
                if radii.x < 0.0 || radii.y < 0.0 {
                    return Err("Print SVG ellipse radius is negative.".into());
                }
                self.push(
                    &Path::new(|builder| {
                        builder.ellipse(Elliptical {
                            center,
                            radii,
                            rotation: iced::Radians(0.0),
                            start_angle: iced::Radians(0.0),
                            end_angle: iced::Radians(std::f32::consts::TAU),
                        });
                        builder.close();
                    }),
                    style,
                )?;
            }
            "line" => self.push(
                &Path::line(
                    Point::new(number(node, "x1", 0.0)?, number(node, "y1", 0.0)?),
                    Point::new(number(node, "x2", 0.0)?, number(node, "y2", 0.0)?),
                ),
                style,
            )?,
            kind => return Err(format!("Print SVG element {kind} is unsupported.")),
        }
        Ok(())
    }

    fn push(&mut self, path: &Path, style: Style) -> Result<(), String> {
        let scale = style.transform.m11.hypot(style.transform.m12);
        let other = style.transform.m21.hypot(style.transform.m22);
        let dot = style.transform.m11.mul_add(
            style.transform.m21,
            style.transform.m12 * style.transform.m22,
        );
        if style.stroke.is_some()
            && !style.cosmetic
            && ((scale - other).abs() > 1e-5 || dot.abs() > 1e-5 * scale * other)
        {
            return Err("Nonuniform print SVG strokes are unsupported.".into());
        }
        let alpha = |color: Color, opacity| Color {
            a: color.a * opacity * style.opacity,
            ..color
        };
        self.operations.push(Operation {
            path: path.transform(&style.transform),
            fill: style.fill.map(|color| alpha(color, style.fill_opacity)),
            stroke: style.stroke.map(|color| alpha(color, style.stroke_opacity)),
            width: if style.cosmetic {
                style.width
            } else {
                style.width * scale
            },
            cosmetic: style.cosmetic,
            cap: style.cap,
            join: style.join,
        });
        Ok(())
    }
}

impl<Message> canvas::Program<Message> for Preview {
    type State = ();
    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let scale = (bounds.width / self.view.width).min(bounds.height / self.view.height);
        let transform = Transform::new(
            scale,
            0.0,
            0.0,
            scale,
            self.view
                .x
                .mul_add(-scale, self.view.width.mul_add(-scale, bounds.width) / 2.0),
            self.view.y.mul_add(
                -scale,
                self.view.height.mul_add(-scale, bounds.height) / 2.0,
            ),
        );
        for operation in &self.operations {
            let path = operation.path.transform(&transform);
            if let Some(color) = operation.fill {
                frame.fill(&path, color);
            }
            if let Some(color) = operation.stroke {
                let width = if operation.cosmetic {
                    operation.width
                } else {
                    operation.width * scale
                };
                if width > 0.0 {
                    if let Some(outline) =
                        super::print_svg_path::outline(&path, width, operation.cap, operation.join)
                    {
                        frame.fill(&outline, color);
                    }
                }
            }
        }
        vec![frame.into_geometry()]
    }
}

pub fn view<Message: 'static>(svg: &str, width: f32, height: f32) -> Element<'static, Message> {
    match Preview::new(svg) {
        Ok(preview) => canvas::Canvas::new(preview)
            .width(width)
            .height(height)
            .into(),
        Err(error) => iced::widget::text(format!("Print preview unavailable: {error}")).into(),
    }
}

impl Style {
    fn with(self, node: &Xml) -> Result<Self, String> {
        for unsupported in [
            "style",
            "clip-path",
            "filter",
            "mask",
            "stroke-dasharray",
            "fill-rule",
        ] {
            if node.attributes.contains_key(unsupported) {
                return Err(format!("Print SVG {unsupported} is unsupported."));
            }
        }
        let mut result = Self {
            opacity: 1.0,
            cosmetic: false,
            ..self
        };
        if let Some(value) = node.attributes.get("transform") {
            let svg = svgtypes::Transform::from_str(value).map_err(|error| error.to_string())?;
            if [svg.a, svg.b, svg.c, svg.d, svg.e, svg.f]
                .iter()
                .any(|value| !value.is_finite() || value.abs() > f64::from(f32::MAX))
            {
                return Err("Print SVG transform is invalid.".into());
            }
            #[allow(
                clippy::cast_possible_truncation,
                reason = "transform numbers are checked for the f32 range"
            )]
            let local = Transform::new(
                svg.a as f32,
                svg.b as f32,
                svg.c as f32,
                svg.d as f32,
                svg.e as f32,
                svg.f as f32,
            );
            result.transform = local.then(&self.transform);
        }
        if let Some(value) = node.attributes.get("fill") {
            result.fill = color(value)?;
        }
        if let Some(value) = node.attributes.get("stroke") {
            result.stroke = color(value)?;
        }
        result.width = number(node, "stroke-width", result.width)?;
        result.fill_opacity = number(node, "fill-opacity", result.fill_opacity)?;
        result.stroke_opacity = number(node, "stroke-opacity", result.stroke_opacity)?;
        result.opacity = number(node, "opacity", 1.0)?;
        if result.width < 0.0
            || [result.fill_opacity, result.stroke_opacity, result.opacity]
                .iter()
                .any(|value| !(0.0..=1.0).contains(value))
        {
            return Err("Print SVG paint is invalid.".into());
        }
        if let Some(value) = node.attributes.get("vector-effect") {
            result.cosmetic = match value.as_str() {
                "non-scaling-stroke" => true,
                "none" => false,
                _ => return Err("Print SVG vector effect is unsupported.".into()),
            };
        }
        if let Some(value) = node.attributes.get("stroke-linecap") {
            result.cap = match value.as_str() {
                "round" => LineCap::Round,
                "square" => LineCap::Square,
                "butt" => LineCap::Butt,
                _ => return Err("Print SVG line cap is unsupported.".into()),
            };
        }
        if let Some(value) = node.attributes.get("stroke-linejoin") {
            result.join = match value.as_str() {
                "round" => LineJoin::Round,
                "bevel" => LineJoin::Bevel,
                "miter" => LineJoin::Miter,
                _ => return Err("Print SVG line join is unsupported.".into()),
            };
        }
        Ok(result)
    }
}

fn number(node: &Xml, name: &str, default: f32) -> Result<f32, String> {
    let Some(value) = node.attributes.get(name) else {
        return Ok(default);
    };
    let value = value.parse::<f32>().map_err(|error| error.to_string())?;
    if !value.is_finite() {
        return Err(format!("Print SVG {name} is not finite."));
    }
    Ok(value)
}

fn length(node: &Xml, name: &str, base: f32) -> Result<f32, String> {
    if let Some(value) = node
        .attributes
        .get(name)
        .and_then(|value| value.strip_suffix('%'))
    {
        let percent = value.parse::<f32>().map_err(|error| error.to_string())?;
        if !percent.is_finite() || percent < 0.0 {
            return Err(format!("Print SVG {name} is invalid."));
        }
        return Ok(base * percent / 100.0);
    }
    let length = number(node, name, 0.0)?;
    if length < 0.0 {
        return Err(format!("Print SVG {name} is negative."));
    }
    Ok(length)
}

fn color(value: &str) -> Result<Option<Color>, String> {
    if value == "none" {
        return Ok(None);
    }
    let color = svgtypes::Color::from_str(value).map_err(|error| error.to_string())?;
    Ok(Some(Color::from_rgba8(
        color.red,
        color.green,
        color.blue,
        f32::from(color.alpha) / 255.0,
    )))
}
