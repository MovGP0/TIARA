use super::{Item, Mount, Result, Shape, check::Bounds};
use std::fmt::{self, Write};

pub(super) fn write(name: &str, items: &[Item], bounds: Bounds) -> Result<String> {
    let mut out = String::new();
    header(&mut out, name, items, bounds).map_err(std::io::Error::other)?;
    for item in items {
        record(&mut out, item).map_err(std::io::Error::other)?;
    }
    out.push_str(")\n");
    Ok(out)
}

fn header(out: &mut String, name: &str, items: &[Item], bounds: Bounds) -> fmt::Result {
    let mut attr = "";
    let mut version = "20240108";
    for item in items {
        if let Item::Pad {
            mount, inner_size, ..
        } = item
        {
            if *mount == Mount::ThroughHole {
                attr = "  (attr through_hole)\n";
            } else if attr.is_empty() {
                attr = "  (attr smd)\n";
            }
            if inner_size.is_some() {
                version = "20260206";
            }
        }
    }
    // Position text centres outside all ink and copper, including the
    // rotated extents of back-layer labels and the arc circumcircles.
    let top = bounds.top - 1.5;
    let bottom = bounds.bottom + 1.5;
    writeln!(
        out,
        r#"(footprint "{name}"
  (version {version})
  (generator "TIARA")
  (layer "F.Cu")
  (property "Reference" "REF**" (at 0 {top:.6}) (layer "F.SilkS")
    (effects (font (size 1 1) (thickness 0.15))))
  (property "Value" "{name}" (at 0 {bottom:.6}) (layer "F.Fab")
    (effects (font (size 1 1) (thickness 0.15))))
{attr}"#
    )
}

fn pad(out: &mut String, item: &Item) -> fmt::Result {
    let Item::Pad {
        number,
        mount,
        shape,
        at: [x, y],
        size: [w, h],
        rotation,
        drill,
        inner_size,
        mask,
        paste,
    } = item
    else {
        return Err(fmt::Error);
    };
    let (kind, side) = match mount {
        Mount::ThroughHole => ("thru_hole", "*"),
        Mount::Front => ("smd", "F"),
        Mount::Back => ("smd", "B"),
    };
    let (shape, ratio) = match shape {
        Shape::Circle => ("circle", ""),
        Shape::Rect => ("rect", ""),
        Shape::Oval => ("oval", ""),
        Shape::Roundrect => ("roundrect", " (roundrect_rratio 0.25)"),
    };
    write!(
        out,
        r#"  (pad "{number}" {kind} {shape} (at {x} {y} {rotation}) (size {w} {h})"#
    )?;
    if let Some([dx, dy]) = drill {
        if (dx - dy).abs() < f64::EPSILON {
            write!(out, " (drill {dx})")?;
        } else {
            write!(out, " (drill oval {dx} {dy})")?;
        }
    }
    write!(out, r#" (layers "{side}.Cu""#)?;
    if *paste {
        write!(out, r#" "{side}.Paste""#)?;
    }
    if *mask {
        write!(out, r#" "{side}.Mask""#)?;
    }
    write!(out, "){ratio}")?;
    if let Some([inner_w, inner_h]) = inner_size {
        write!(
            out,
            r#"
    (padstack (mode front_inner_back)
      (layer "Inner" (shape {shape}) (size {inner_w} {inner_h}){ratio})
      (layer "B.Cu" (shape {shape}) (size {w} {h}){ratio}))"#
        )?;
    }
    writeln!(out, ")")
}

fn record(out: &mut String, item: &Item) -> fmt::Result {
    match item {
        Item::Pad { .. } => pad(out, item),
        Item::Text {
            at: [x, y],
            rotation,
            size,
            width,
            text,
            layers,
        } => {
            let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
            for layer in layers {
                let mirror = if layer.starts_with("B.") {
                    " (justify mirror)"
                } else {
                    ""
                };
                writeln!(
                    out,
                    r#"  (fp_text user "{escaped}" (at {x} {y} {rotation}) (layer "{layer}")
    (effects (font (size {size} {size}) (thickness {width})){mirror}))"#
                )?;
            }
            Ok(())
        }
        Item::Line {
            start,
            end,
            width,
            layers,
        }
        | Item::Rect {
            start,
            end,
            width,
            layers,
        } => {
            let key = if matches!(item, Item::Line { .. }) {
                "fp_line"
            } else {
                "fp_rect"
            };
            let [x, y] = start;
            let [ex, ey] = end;
            drawing(
                out,
                &format!("{key} (start {x} {y}) (end {ex} {ey})"),
                *width,
                layers,
            )
        }
        Item::Circle {
            center: [x, y],
            end: [ex, ey],
            width,
            layers,
        } => drawing(
            out,
            &format!("fp_circle (center {x} {y}) (end {ex} {ey})"),
            *width,
            layers,
        ),
        Item::Arc {
            start: [x, y],
            mid: [mx, my],
            end: [ex, ey],
            width,
            layers,
        } => drawing(
            out,
            &format!("fp_arc (start {x} {y}) (mid {mx} {my}) (end {ex} {ey})"),
            *width,
            layers,
        ),
    }
}

fn drawing(out: &mut String, geometry: &str, width: f64, layers: &[String]) -> fmt::Result {
    let fill = if geometry.starts_with("fp_rect ") || geometry.starts_with("fp_circle ") {
        " (fill none)"
    } else {
        ""
    };
    for layer in layers {
        writeln!(
            out,
            r#"  ({geometry} (stroke (width {width}) (type solid)){fill} (layer "{layer}"))"#
        )?;
    }
    Ok(())
}
