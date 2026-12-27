//! Encode one library component using the native DDB device and primitive layouts.
//! Keep terminal locations exact. Report representational losses before writing.
use std::collections::{BTreeMap, BTreeSet};
use tiara_circuit::ddb_device::UNITS_PER_SQUARE;
use tiara_format_ddb::{Bounds, Device, Element, Primitive, Record, ShortString};
use tiara_parts::{
    Component, Terminal,
    drawing::{Color, Fill, Geometry, Graphic, Label, Point},
};

#[cfg(test)]
#[path = "write_ddb/tests.rs"]
mod tests;

const VERSION: u16 = 0x105;
const GRID: i32 = 1_270_000;
const NM: i32 = GRID / UNITS_PER_SQUARE as i32;
const MAX_GRAPHICS: usize = 16_384;
const RANGE: &str = "drawing lies outside the supported DDB coordinate range";
const ROUNDING: &str = "Artwork coordinates and pen widths are rounded to native DDB units.";
const STYLES: &str = "Only the first body style is exported.";

struct Writer<'a> {
    warnings: &'a mut BTreeSet<String>,
    bounds: Option<Bounds>,
    drawing: Vec<Primitive>,
}

pub(in crate::desktop::parts) fn encode(
    part: &Component,
    warnings: &mut BTreeSet<String>,
) -> Result<Record, String> {
    let writer = Writer {
        warnings,
        bounds: None,
        drawing: Vec::new(),
    };
    writer
        .device(part)
        .map_err(|why| format!("Cannot export '{}' to DDB: {why}.", part.name))
}

impl Writer<'_> {
    fn warn(&mut self, message: &str) {
        if !self.warnings.contains(message) {
            self.warnings.insert(message.into());
        }
    }

    fn device(mut self, part: &Component) -> Result<Record, String> {
        if part.name.trim().is_empty() {
            return Err("missing symbol name".into());
        }
        let name =
            ShortString::from_text(&part.name).map_err(|_| "invalid or oversized device name")?;
        let reference = part.field("Reference");
        let label = ShortString::from_text(reference)
            .map_err(|_| "invalid or oversized reference designator")?;
        if !part.bonds.is_empty() || !part.package_bonds.is_empty() {
            return Err("internally bonded terminals cannot be represented".into());
        }
        if part.power.is_some() {
            return Err("implicit power-net connections cannot be represented".into());
        }
        if part.pins.iter().any(|p| p.unit > 1) || part.artwork.graphics.iter().any(|g| g.unit > 1)
        {
            return Err("multi-unit symbols cannot be represented".into());
        }
        if part.body_styles.len() > 1
            || !matches!(
                part.body_styles.first().map(String::as_str),
                None | Some("Standard")
            )
        {
            self.warn(STYLES);
        }
        if part
            .fields
            .iter()
            .any(|f| f.name != "Reference" && !(f.name == "Value" && f.value == part.name))
        {
            self.warn("Custom properties, differing values and footprint assignments are omitted.");
        }
        if part.simulation.is_some()
            || !part.include_in_bom
            || !part.on_board
            || part.exclude_from_sim
        {
            self.warn("Simulation assignments, BOM and board flags are omitted.");
        }
        for g in &part.artwork.graphics {
            if g.style > 1 {
                self.warn(STYLES);
            } else {
                self.graphic(g)?;
            }
        }
        self.pins(part)?;
        let bounds = self.bounds.unwrap_or_default();
        let element = Element {
            bounds: [bounds; 3],
            drawing: [self.drawing, Vec::new()],
            ..Element::default()
        };
        Ok(Record::Device {
            version: VERSION,
            device: Device {
                kind: 3,
                flags: 1,
                extra: Some(0),
                name,
                label,
                elements: vec![element],
                ..Device::default()
            },
        })
    }

    fn pins(&mut self, part: &Component) -> Result<(), String> {
        // DDB records do not encode a separate pad identifier. The ordinal is
        // the pad ID, even when the KiCad file stores the pins out of order.
        let mut ordered = BTreeMap::new();
        let mut positions = BTreeSet::new();
        let mut labels = BTreeSet::new();
        for pin in &part.pins {
            if pin.style > 1 {
                if !part.pins.iter().any(|p| {
                    p.style <= 1
                        && p.number == pin.number
                        && p.name == pin.name
                        && p.position_nm == pin.position_nm
                        && p.angle == pin.angle
                        && p.hidden == pin.hidden
                        && p.electrical == pin.electrical
                }) {
                    return Err(format!("alternate style changes terminal '{}'", pin.number));
                }
                self.warn(STYLES);
                continue;
            }
            if pin.hidden {
                return Err(format!(
                    "hidden terminal '{}' cannot be represented",
                    pin.number
                ));
            }
            if pin.electrical == "no_connect" {
                return Err(format!(
                    "no-connect terminal '{}' would become connectable",
                    pin.number
                ));
            }
            let id = pin
                .number
                .parse::<usize>()
                .map_err(|_| format!("terminal '{}' has no numeric DDB ordinal", pin.number))?;
            if pin.number != id.to_string() || id == 0 {
                return Err(format!(
                    "terminal '{}' has no exact DDB ordinal",
                    pin.number
                ));
            }
            if ordered.insert(id, pin).is_some() || !positions.insert(pin.position_nm) {
                return Err(format!(
                    "missing, duplicate or stacked terminal '{}'",
                    pin.number
                ));
            }
            if pin.position_nm.iter().any(|v| v % GRID != 0) {
                return Err(format!(
                    "terminal '{}' is off the 1.27 mm DDB grid",
                    pin.number
                ));
            }
            if ordered.len() > 512 {
                return Err("more than 512 terminals cannot be placed".into());
            }
        }
        for (index, (id, pin)) in ordered.into_iter().enumerate() {
            if id != index + 1 {
                return Err(format!(
                    "missing terminal {} before terminal '{id}'",
                    index + 1
                ));
            }
            let label = if pin.name.is_empty() || pin.name == "~" {
                &pin.number
            } else {
                &pin.name
            };
            if !labels.insert(label) {
                return Err(format!(
                    "duplicate DDB contact label '{label}' is ambiguous"
                ));
            }
            if pin.electrical != "unspecified" || !pin.functions.is_empty() {
                self.warn("Electrical pin types and alternate pin functions are omitted.");
            }
            if (part.artwork.show_names && pin.name_size_nm > 0)
                || (part.artwork.show_numbers && pin.number_size_nm > 0)
            {
                self.warn("Pin label visibility, position and typography differ in DDB.");
            }
            if label != &pin.name {
                self.warn("Unnamed pins use their package pad number as a label.");
            }
            self.pin(pin, label)?;
        }
        Ok(())
    }

    fn pin(&mut self, pin: &Terminal, name: &str) -> Result<(), String> {
        let mut body = vec![0; 46];
        for (i, c) in name.chars().enumerate() {
            if i >= 16 || c.is_control() || u8::try_from(c).is_err() {
                return Err(format!(
                    "terminal '{}' label '{name}' does not fit the 16-byte DDB pin name",
                    pin.number
                ));
            }
            body[i + 1] = u8::try_from(c).map_err(|_| "invalid pin character")?;
            body[0] += 1;
        }
        let lead = pin.length_nm.saturating_add(2 * NM) / (4 * NM);
        if !(0..=15).contains(&lead) || pin.length_nm < 0 {
            return Err(format!(
                "terminal '{}' lead length exceeds the DDB range",
                pin.number
            ));
        }
        if lead * 4 * NM != pin.length_nm {
            self.warn(
                "Pin lead lengths are rounded to 0.635 mm steps. Contact positions stay exact.",
            );
        }
        let flags = match pin.shape.as_str() {
            "line" => 0,
            "inverted" => 1,
            "clock" => 2,
            "inverted_clock" => 3,
            _ => {
                self.warn("Unsupported pin decorations are replaced by straight leads.");
                0
            }
        };
        body[19] = u8::try_from(lead).map_err(|_| "invalid lead length")? * 16 + flags;
        body[20] = match pin.angle {
            0 => 0,
            270 => 1,
            180 => 2,
            90 => 3,
            _ => {
                return Err(format!(
                    "terminal '{}' has a non-cardinal direction",
                    pin.number
                ));
            }
        };
        let [x, y] = self.point(pin.position_nm)?;
        body[21..23].copy_from_slice(&x.to_le_bytes());
        body[23..25].copy_from_slice(&y.to_le_bytes());
        self.push(100, body)
    }

    fn push(&mut self, kind: u32, body: Vec<u8>) -> Result<(), String> {
        if self.drawing.len() >= MAX_GRAPHICS {
            return Err("too many drawing primitives".into());
        }
        self.drawing.push(Primitive {
            kind,
            version: u32::from(VERSION),
            body,
        });
        Ok(())
    }

    fn unit(&mut self, value: i32) -> Result<i16, String> {
        if value % NM != 0 {
            self.warn(ROUNDING);
        }
        let half = i64::from(value.signum() * (NM / 2));
        i16::try_from((i64::from(value) + half) / i64::from(NM)).map_err(|_| RANGE.into())
    }

    fn point(&mut self, [x, y]: Point) -> Result<[i16; 2], String> {
        let x = self.unit(x)?;
        let y = self.unit(y)?.checked_neg().ok_or(RANGE)?;
        let b = self.bounds.get_or_insert(Bounds {
            left: x,
            top: y,
            right: x,
            bottom: y,
        });
        b.left = b.left.min(x);
        b.top = b.top.min(y);
        b.right = b.right.max(x);
        b.bottom = b.bottom.max(y);
        Ok([x, y])
    }

    fn color(&mut self, color: Option<Color>) -> [u8; 4] {
        let [r, g, b, a] = color.unwrap_or([0, 0, 0, 255]);
        if a != 255 {
            self.warn("Color transparency is omitted.");
        }
        [r, g, b, 0]
    }

    fn paint(&mut self, g: &Graphic, body: &mut Vec<u8>) -> Result<(), String> {
        if !matches!(g.stroke.pattern.as_str(), "default" | "solid") || g.stroke.width_nm < 0 {
            self.warn("Patterned and hidden strokes become solid strokes.");
        }
        let ink = self.color(g.stroke.color);
        let fill = match g.fill {
            Fill::None => 0xffff_fffe_u32.to_le_bytes(),
            Fill::Outline => ink,
            Fill::Color { rgba } => self.color(Some(rgba)),
            Fill::Background => {
                self.warn("Background fills are converted to opaque white.");
                [255, 255, 255, 0]
            }
        };
        body.extend(ink);
        body.extend(fill);
        body.extend(self.unit(g.stroke.width_nm.max(0))?.to_le_bytes());
        Ok(())
    }

    fn graphic(&mut self, g: &Graphic) -> Result<(), String> {
        let (mode, start, end) = match &g.geometry {
            Geometry::Rectangle { start, end } => (0, *start, *end),
            Geometry::Circle {
                center: [x, y],
                radius_nm: r,
            } => {
                if *r <= 0 {
                    return Err("invalid circle radius".into());
                }
                (
                    1,
                    [
                        x.checked_sub(*r).ok_or(RANGE)?,
                        y.checked_sub(*r).ok_or(RANGE)?,
                    ],
                    [
                        x.checked_add(*r).ok_or(RANGE)?,
                        y.checked_add(*r).ok_or(RANGE)?,
                    ],
                )
            }
            Geometry::Polyline { points } => return self.path(g, points),
            Geometry::Text { label } => return self.text(label),
            Geometry::Arc { .. } | Geometry::Bezier { .. } => {
                self.warn("Curves are approximated with straight segments.");
                return self.path(g, &sample(&g.geometry)?);
            }
        };
        let mut body = vec![mode];
        put_point(&mut body, self.point(start)?);
        put_point(&mut body, self.point(end)?);
        self.paint(g, &mut body)?;
        self.push(102, body)
    }

    fn path(&mut self, g: &Graphic, points: &[Point]) -> Result<(), String> {
        if points.len() < 2 {
            return Err("invalid polyline".into());
        }
        if points.first() == points.last() && points.len() >= 4 {
            let count = i16::try_from(points.len() - 1).map_err(|_| "too many polygon vertices")?;
            // A zero origin makes each relative vertex an absolute DDB point.
            let mut body = vec![0; 8];
            self.paint(g, &mut body)?;
            body.extend(count.to_le_bytes());
            for &p in &points[..points.len() - 1] {
                put_point(&mut body, self.point(p)?);
            }
            return self.push(104, body);
        }
        if g.fill != Fill::None
            || g.stroke.width_nm != 0
            || g.stroke.color.is_some()
            || !matches!(g.stroke.pattern.as_str(), "solid" | "default")
        {
            self.warn("Open paths use the native line style without a fill.");
        }
        let mut from = self.point(points[0])?;
        for &p in &points[1..] {
            let to = self.point(p)?;
            if to != from {
                let mut body = Vec::with_capacity(28);
                put_point(&mut body, from);
                put_point(&mut body, to);
                body.resize(28, 0);
                self.push(101, body)?;
            }
            from = to;
        }
        Ok(())
    }

    fn text(&mut self, t: &Label) -> Result<(), String> {
        if !t.value.is_ascii()
            || t.value.len() > 255
            || t.value.contains('~')
            || t.value.chars().any(char::is_control)
            || t.size_nm[0] <= 0
        {
            self.warn("Non-ASCII, multiline, overbar, invalid or oversized text is omitted.");
            return Ok(());
        }
        if t.thickness_nm.is_some_and(|width| width > 0) {
            self.warn("DDB text does not retain an explicit font stroke thickness.");
        }
        if t.angle != 0
            || t.box_size.is_some()
            || t.justify != ["left", "top"]
            || t.size_nm[0] != t.size_nm[1]
        {
            self.warn("Text uses upright, top-left alignment without boxes or independent horizontal scaling.");
        }
        let face = match t.face.as_deref() {
            Some(s)
                if s.is_ascii()
                    && !s.chars().any(char::is_control)
                    && s.len() <= 255
                    && !s.eq_ignore_ascii_case("Symbol") =>
            {
                s
            }
            _ => {
                self.warn("Unavailable or unspecified text fonts are replaced by Arial.");
                "Arial"
            }
        };
        let mut body = Vec::new();
        for s in [&t.value[..], face] {
            body.push(u8::try_from(s.len()).map_err(|_| "invalid text length")?);
            body.extend(s.as_bytes());
            body.push(0);
        }
        put_point(&mut body, self.point(t.at)?);
        let scale = f64::from(t.size_nm[0]) * 1.25 / f64::from(NM) * 3.0 / 32.0;
        body.extend(scale.to_le_bytes());
        body.extend([u8::from(t.bold), u8::from(t.italic)]);
        body.extend(self.color(t.color));
        self.push(103, body)
    }
}

fn put_point(body: &mut Vec<u8>, [x, y]: [i16; 2]) {
    body.extend(x.to_le_bytes());
    body.extend(y.to_le_bytes());
}

#[allow(
    clippy::suboptimal_flops,
    reason = "Keep the circumcenter and cubic interpolation formulas legible."
)]
fn sample(curve: &Geometry) -> Result<Vec<Point>, String> {
    let mut points = Vec::with_capacity(33);
    match *curve {
        Geometry::Bezier {
            points: [start, control_a, control_b, end],
        } => {
            for i in 0..=32 {
                let t = f64::from(i) / 32.0;
                let u = 1.0 - t;
                let mut p = [0; 2];
                for j in 0..2 {
                    p[j] = nearest(
                        u * u * u * f64::from(start[j])
                            + 3.0 * u * u * t * f64::from(control_a[j])
                            + 3.0 * u * t * t * f64::from(control_b[j])
                            + t * t * t * f64::from(end[j]),
                    )?;
                }
                points.push(p);
            }
        }
        Geometry::Arc { start, mid, end } => {
            let [x, y] = start.map(f64::from);
            let [mx, my] = mid.map(f64::from);
            let [ex, ey] = end.map(f64::from);
            let (ax, ay, bx, by) = (mx - x, my - y, ex - x, ey - y);
            let cross = ax * by - ay * bx;
            if cross.abs() < f64::EPSILON {
                return Err("degenerate three-point arc".into());
            }
            let a = ax * ax + ay * ay;
            let b = bx * bx + by * by;
            let cx = x + (a * by - b * ay) / (2.0 * cross);
            let cy = y + (ax * b - bx * a) / (2.0 * cross);
            let first = (y - cy).atan2(x - cx);
            let last = (ey - cy).atan2(ex - cx);
            let sweep = cross.signum()
                * ((last - first) * cross.signum()).rem_euclid(std::f64::consts::TAU);
            let radius = (x - cx).hypot(y - cy);
            points.push(start);
            for i in 1..32 {
                let (sin, cos) = (first + sweep * f64::from(i) / 32.0).sin_cos();
                points.push([nearest(cx + radius * cos)?, nearest(cy + radius * sin)?]);
            }
            points.push(end);
        }
        _ => return Err("unexpected curve type".into()),
    }
    Ok(points)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "The rounded coordinate is range-checked before conversion."
)]
fn nearest(n: f64) -> Result<i32, String> {
    if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n.round()) {
        return Err(RANGE.into());
    }
    Ok(n.round() as i32)
}
