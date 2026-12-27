//! Map DDB devices to the library manager's editable-document representation.
//! The DDB payload itself remains the source for lossless library export.
use std::collections::BTreeSet;
use std::io::Cursor;
use tiara_circuit::{
    ddb_device::{self, Facing, Figure, Place, UNITS_PER_SQUARE},
    ddb_graphics::{Shape, ShapeMode, Text},
    ddb_picture::Picture,
    obss::Container,
    schematic_document::Pin,
    symbol_library::drawing_from_device,
};
use tiara_parts::{
    Component, Field, Terminal,
    drawing::{Artwork, Color, Fill, Geometry, Graphic, Label, Point, Stroke},
};

#[cfg(test)]
#[path = "ddb/tests.rs"]
mod tests;

// Align one sheet square with the standard library grid. Native DDB coordinates
// grow downwards, whereas the shared library artwork uses positive Y upwards.
const GRID: i32 = 1_270_000;
const NM: i32 = GRID / UNITS_PER_SQUARE as i32;
const RANGE: &str = "DDB drawing exceeds the coordinate range.";
// A bitmap run becomes an individual SVG rectangle in a library preview.
// Bound that expansion independently of the size of the original DDB.
const MAX_GRAPHICS: usize = 16_384;

pub(super) fn visit(
    bytes: &[u8],
    emit: &mut dyn FnMut(Component) -> Result<(), String>,
) -> Result<(), String> {
    let mut container = Container::open(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    // The container returns headers only. Borrow each bounded payload directly
    // and release its decoded drawing before proceeding to the next device.
    let records = container.records().map_err(|e| e.to_string())?;
    if !records
        .last()
        .is_some_and(tiara_circuit::obss::Record::ends_the_file)
    {
        return Err("Missing DDB end marker.".into());
    }
    let mut names = BTreeSet::new();
    for record in records {
        if record.tag != tiara_format_ddb::DEVICE_TAG {
            continue;
        }
        let start = usize::try_from(record.data_at).map_err(|_| "Invalid DDB offset.")?;
        let end = usize::try_from(record.next()).map_err(|_| "Invalid DDB length.")?;
        let data = bytes.get(start..end).ok_or("Truncated DDB record.")?;
        let device =
            ddb_device::read_device(data, record.sub, record.data_at).map_err(|e| e.to_string())?;
        if device.name.trim().is_empty() || !names.insert(device.name.clone()) {
            return Err(format!(
                "Missing or duplicate DDB symbol name '{}'.",
                device.name
            ));
        }
        let part = component(&device).map_err(|e| format!("DDB symbol '{}': {e}", device.name))?;
        emit(part)?;
    }
    if names.is_empty() {
        return Err("No device records in DDB library.".into());
    }
    Ok(())
}

fn component(device: &ddb_device::Device) -> Result<Component, &'static str> {
    let drawing = drawing_from_device(device);
    let designator = match drawing.designator.trim() {
        "" | "Label" => "U",
        label => label,
    };
    let field = |key: &str, value: &str| Field {
        name: key.into(),
        value: value.into(),
    };
    let mut fields = vec![
        field("Reference", designator),
        field("Value", &device.name),
        field("TINA Label", &drawing.designator),
    ];
    let mut graphics = Vec::new();
    let mut partial = device.canonical_element().is_none();
    for figure in drawing.figures {
        match figure {
            Figure::Pin { at, .. } => {
                if at.x % UNITS_PER_SQUARE != 0 || at.y % UNITS_PER_SQUARE != 0 {
                    return Err("Off-grid DDB terminal.");
                }
            }
            Figure::Unknown { kind: 100 } => return Err("Malformed DDB terminal."),
            Figure::Unknown { .. } => partial = true,
            _ if graphics.len() >= MAX_GRAPHICS => partial = true,
            Figure::Picture(picture) if picture.runs.len() > MAX_GRAPHICS - graphics.len() => {
                partial = true;
            }
            Figure::Picture(picture) => bitmap(&mut graphics, &picture)?,
            Figure::Text(text) => {
                if let Some(label) = label(&text)? {
                    graphics.push(graphic(
                        Geometry::Text {
                            label: Box::new(label),
                        },
                        [0; 3],
                        None,
                        0,
                    ));
                } else {
                    partial = true;
                }
            }
            Figure::Line { from, to } => graphics.push(line(&[from, to])?),
            Figure::Polyline { points } => graphics.push(line(&points)?),
            Figure::Polygon(polygon) => {
                let mut points = polygon.points;
                if let Some(first) = points.first().copied() {
                    points.push(first);
                }
                graphics.push(graphic(
                    path(&points)?,
                    polygon.stroke,
                    polygon.fill,
                    polygon.width,
                ));
            }
            Figure::Shape(shape) => graphics.push(graphic(
                geometry(&shape)?,
                shape.stroke,
                shape.fill,
                shape.width,
            )),
        }
    }
    if partial {
        fields.push(field(
            "TINA Preview",
            "Some native artwork cannot be displayed.",
        ));
    }
    let pins = drawing
        .pins
        .into_iter()
        .enumerate()
        .map(|(index, pin)| terminal(index, pin))
        .collect::<Result<_, _>>()?;
    Ok(Component {
        name: device.name.clone(),
        power: None,
        bonds: vec![],
        package_bonds: vec![],
        fields,
        pins,
        // Native labels and leads are already separate drawing primitives.
        artwork: Artwork {
            graphics,
            show_names: false,
            show_numbers: false,
            name_offset_nm: 0,
        },
        body_styles: vec!["Standard".into()],
        simulation: None,
        include_in_bom: true,
        on_board: true,
        exclude_from_sim: false,
    })
}

fn terminal(index: usize, pin: Pin) -> Result<Terminal, &'static str> {
    Ok(Terminal {
        // A DDB pin has a label, not a separate package pad number. Preserve
        // repeated or empty labels and give each terminal its own ordinal.
        number: (index + 1).to_string(),
        name: pin.name,
        show_stack_numbers: false,
        functions: Vec::new(),
        function: 0,
        electrical: "unspecified".into(),
        shape: "line".into(),
        hidden: false,
        position_nm: [
            pin.offset.x.checked_mul(GRID).ok_or(RANGE)?,
            pin.offset.y.checked_mul(-GRID).ok_or(RANGE)?,
        ],
        angle: match pin.facing {
            Facing::Left => 0,
            Facing::Down => 90,
            Facing::Right => 180,
            Facing::Up => 270,
        },
        length_nm: 0,
        name_size_nm: 0,
        number_size_nm: 0,
        unit: 1,
        style: 1,
    })
}

fn point(p: Place) -> Result<Point, &'static str> {
    Ok([
        i32::from(p.x).checked_mul(NM).ok_or(RANGE)?,
        i32::from(p.y).checked_mul(-NM).ok_or(RANGE)?,
    ])
}

fn path(points: &[Place]) -> Result<Geometry, &'static str> {
    Ok(Geometry::Polyline {
        points: points
            .iter()
            .copied()
            .map(point)
            .collect::<Result<_, _>>()?,
    })
}

fn line(points: &[Place]) -> Result<Graphic, &'static str> {
    Ok(graphic(path(points)?, [0; 3], None, 0))
}

const fn rgba([r, g, b]: [u8; 3]) -> Color {
    [r, g, b, 255]
}

fn graphic(geometry: Geometry, stroke: [u8; 3], fill: Option<[u8; 3]>, width: u16) -> Graphic {
    Graphic {
        unit: 1,
        style: 1,
        stroke: Stroke {
            width_nm: i32::from(width).saturating_mul(NM),
            color: Some(rgba(stroke)),
            pattern: "solid".into(),
        },
        fill: fill.map_or(Fill::None, |color| Fill::Color { rgba: rgba(color) }),
        geometry,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Validate the rounded drawing coordinate first."
)]
fn rounded(value: f64) -> Result<i32, &'static str> {
    let n = value.round();
    if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) {
        return Err(RANGE);
    }
    Ok(n as i32)
}

fn geometry(shape: &Shape) -> Result<Geometry, &'static str> {
    let start = point(shape.from)?;
    let end = point(shape.to)?;
    if start[0] == end[0] || start[1] == end[1] {
        return Ok(Geometry::Polyline {
            points: vec![start, end],
        });
    }
    let [x, y] = start.map(f64::from);
    let dx = f64::from(end[0]) - x;
    let dy = f64::from(end[1]) - y;
    match shape.mode {
        ShapeMode::Rectangle => Ok(Geometry::Rectangle { start, end }),
        ShapeMode::Ellipse if start[0].abs_diff(end[0]) == start[1].abs_diff(end[1]) => {
            Ok(Geometry::Circle {
                center: [rounded(x + dx / 2.0)?, rounded(y + dy / 2.0)?],
                radius_nm: rounded(dx.abs() / 2.0)?,
            })
        }
        // Shared artwork has circular arcs only. Keep both radii and the
        // native quarter-arc sweep by sampling sixteen points per quadrant.
        ShapeMode::Ellipse | ShapeMode::QuarterArc => {
            let full = shape.mode == ShapeMode::Ellipse;
            let mut points = Vec::new();
            for i in 0..=if full { 64 } else { 16 } {
                let (sin, cos) = (f64::from(i) * std::f64::consts::TAU / 64.0).sin_cos();
                let (px, py) = if full {
                    (x + dx * (1.0 + sin) / 2.0, y + dy * (1.0 - cos) / 2.0)
                } else {
                    (dx.mul_add(sin, x), dy.mul_add(1.0 - cos, y))
                };
                points.push([rounded(px)?, rounded(py)?]);
            }
            if !full && shape.fill.is_some() {
                points.push([start[0], end[1]]);
            }
            Ok(Geometry::Polyline { points })
        }
    }
}

fn label(text: &Text) -> Result<Option<Label>, &'static str> {
    let Ok(formatted) = text.formatted() else {
        return Ok(None);
    };
    let mut value = String::new();
    for (index, c) in formatted.text.chars().enumerate() {
        value.push(c);
        if formatted
            .overbars
            .iter()
            .any(|r| (r.start..r.end).contains(&index))
        {
            value.push('\u{305}');
        }
    }
    // LibraryDrawing renders the em at 1.25 times the library text height.
    let size = rounded(text.em_size() * f64::from(NM) / 1.25)?;
    Ok(Some(Label {
        value,
        at: point(text.at)?,
        angle: 0,
        size_nm: [size, size],
        thickness_nm: None,
        face: Some(text.font.clone()),
        bold: text.bold,
        italic: text.italic,
        justify: vec!["left".into(), "top".into()],
        color: Some(rgba(text.color)),
        box_size: None,
        margins: [0; 4],
    }))
}

fn bitmap(graphics: &mut Vec<Graphic>, picture: &Picture) -> Result<(), &'static str> {
    let [x, y] = point(picture.at)?.map(f64::from);
    let step = f64::from(NM) / f64::from(picture.pixels_per_unit());
    let pixel = |a: u32, b: u32| -> Result<Point, &'static str> {
        Ok([
            rounded(f64::from(a).mul_add(step, x))?,
            rounded(f64::from(b).mul_add(-step, y))?,
        ])
    };
    for run in picture.runs.iter() {
        let start = pixel(run.x, run.y)?;
        let end = pixel(run.x + run.width, run.y + run.height)?;
        let mut rect = graphic(
            Geometry::Rectangle { start, end },
            run.rgb,
            Some(run.rgb),
            0,
        );
        rect.stroke.width_nm = -1;
        graphics.push(rect);
    }
    Ok(())
}
