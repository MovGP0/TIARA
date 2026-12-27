//! Altium drawing coordinates use a Y-up tenth-grid and signed fractions.
use super::{Warnings, invalid, io, pins::scaled, text};
use std::fmt::Write as _;
use tiara_parts::drawing::{Color, Fill, Geometry, Graphic, Label, Point};

fn color([r, g, b, a]: Color, warnings: &mut Warnings) -> u32 {
    if a != 255 {
        warnings.insert("Artwork colors are opaque in SchLib.".into());
    }
    u32::from_le_bytes([r, g, b, 0])
}

fn dimension(out: &mut String, key: &str, nm: i32) -> io::Result<()> {
    let raw = scaled(i64::from(nm));
    write!(out, "|{key}={}", raw / 100_000).map_err(io::Error::other)?;
    if raw % 100_000 != 0 {
        write!(out, "|{key}_Frac={}", raw % 100_000).map_err(io::Error::other)?;
    }
    Ok(())
}

fn point(out: &mut String, prefix: &str, [x, y]: Point) -> io::Result<()> {
    dimension(out, &format!("{prefix}.X"), x)?;
    dimension(out, &format!("{prefix}.Y"), y)
}

pub(super) fn encode(g: &Graphic, index: usize, warnings: &mut Warnings) -> io::Result<String> {
    let filled = g.fill != Fill::None;
    let kind = match &g.geometry {
        Geometry::Rectangle { .. } => 14,
        Geometry::Circle { .. } => 8,
        Geometry::Arc { .. } if !filled => 12,
        Geometry::Polyline { .. } if filled => 7,
        Geometry::Polyline { .. } => 6,
        Geometry::Bezier { .. } if !filled => 5,
        Geometry::Text { .. } if !filled => 4,
        _ => return Err(invalid("Unsupported filled arc, text or Bezier curve.")),
    };
    let mut record = format!("|RECORD={kind}|OwnerIndex=0|OwnerPartId=1|IndexInSheet={index}");
    let line = color(g.stroke.color.unwrap_or([128, 0, 0, 255]), warnings);
    if let Geometry::Text { label } = &g.geometry {
        label_record(&mut record, label, warnings)?;
        return Ok(record);
    }
    let width = match g.stroke.width_nm {
        ..=139_700 => 0,
        139_701..=508_000 => 1,
        508_001..=1_016_000 => 2,
        _ => 3,
    };
    warnings
        .insert("Artwork is adapted to SchLib line widths, fonts and coordinate precision.".into());
    if !matches!(g.stroke.pattern.as_str(), "default" | "solid") {
        warnings.insert("Dashed or patterned strokes become solid lines.".into());
    }
    write!(record, "|Color={line}|LineWidth={width}").map_err(io::Error::other)?;
    if filled {
        let fill = match g.fill {
            Fill::Color { rgba } => color(rgba, warnings),
            Fill::Outline => line,
            Fill::Background | Fill::None => 11_599_871,
        };
        write!(record, "|IsSolid=T|AreaColor={fill}").map_err(io::Error::other)?;
    }
    match &g.geometry {
        Geometry::Rectangle { start, end } => {
            if start[0] == end[0] || start[1] == end[1] {
                return Err(invalid("Degenerate rectangle."));
            }
            point(&mut record, "Location", *start)?;
            point(&mut record, "Corner", *end)?;
        }
        Geometry::Circle { center, radius_nm } => {
            if *radius_nm <= 0 {
                return Err(invalid("Invalid circle radius."));
            }
            point(&mut record, "Location", *center)?;
            dimension(&mut record, "Radius", *radius_nm)?;
            dimension(&mut record, "SecondaryRadius", *radius_nm)?;
        }
        Geometry::Arc { start, mid, end } => arc(&mut record, *start, *mid, *end)?,
        Geometry::Polyline { points } => vertices(&mut record, points, filled)?,
        Geometry::Bezier { points } => vertices(&mut record, points, false)?,
        Geometry::Text { .. } => return Err(invalid("Invalid artwork.")),
    }
    Ok(record)
}

fn vertices(out: &mut String, points: &[Point], filled: bool) -> io::Result<()> {
    if points.len() < if filled { 3 } else { 2 } || points.len() > 8192 {
        return Err(invalid("Invalid number of vertices in SchLib path."));
    }
    write!(out, "|LocationCount={}", points.len()).map_err(io::Error::other)?;
    for (i, [x, y]) in points.iter().enumerate() {
        let n = i + 1;
        dimension(out, &format!("X{n}"), *x)?;
        dimension(out, &format!("Y{n}"), *y)?;
    }
    Ok(())
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Round after checking the computed circle against the coordinate range."
)]
fn rounded(value: f64) -> io::Result<i32> {
    if !(-1_000_000_000.0..=1_000_000_000.0).contains(&value) {
        return Err(invalid("Arc exceeds the supported drawing area."));
    }
    Ok(value.round() as i32)
}

fn arc(out: &mut String, start: Point, mid: Point, end: Point) -> io::Result<()> {
    let [x, y] = start.map(f64::from);
    let [mx, my] = mid.map(f64::from);
    let [ex, ey] = end.map(f64::from);
    let (ax, ay, bx, by) = (mx - x, my - y, ex - x, ey - y);
    let determinant = 2.0 * ax.mul_add(by, -ay * bx);
    if determinant.abs() < 1.0 {
        return Err(invalid(
            "Cannot determine a unique circle through the three arc points.",
        ));
    }
    let mid_squared = ax.mul_add(ax, ay * ay);
    let end_squared = bx.mul_add(bx, by * by);
    let dx = mid_squared.mul_add(by, -ay * end_squared) / determinant;
    let dy = end_squared.mul_add(ax, -mid_squared * bx) / determinant;
    let center = [rounded(x + dx)?, rounded(y + dy)?];
    let radius = rounded(dx.hypot(dy))?;
    let angle = |x: f64, y: f64| y.atan2(x).to_degrees().rem_euclid(360.0);
    let mut first = angle(-dx, -dy);
    let mut last = angle(bx - dx, by - dy);
    if determinant < 0.0 {
        std::mem::swap(&mut first, &mut last);
    }
    point(out, "Location", center)?;
    dimension(out, "Radius", radius)?;
    write!(out, "|StartAngle={first}|EndAngle={last}").map_err(io::Error::other)
}

fn label_record(out: &mut String, label: &Label, warnings: &mut Warnings) -> io::Result<()> {
    if label.box_size.is_some() || label.angle % 900 != 0 {
        return Err(invalid(
            "Unsupported text box or non-cardinal label rotation.",
        ));
    }
    let has = |word: &str| label.justify.iter().any(|j| j == word);
    let x = if has("left") {
        0
    } else if has("right") {
        2
    } else {
        1
    };
    let y = if has("bottom") {
        0
    } else if has("top") {
        2
    } else {
        1
    };
    let shade = color(label.color.unwrap_or([0, 0, 0, 255]), warnings);
    warnings.insert("Text is rendered with the SchLib default font and size.".into());
    point(out, "Location", label.at)?;
    write!(
        out,
        "|FontID=1|Color={shade}|Justification={}|Orientation={}",
        3 * x + y,
        label.angle.rem_euclid(3600) / 900
    )
    .map_err(io::Error::other)?;
    text(out, "Text", &label.value)
}
