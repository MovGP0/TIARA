//! Standalone `KiCad` footprints. Geometry is already validated and in mm.
use super::{Family, Land, Shape, Spec};
use std::fmt::{self, Write};
use std::io;
use tiara_kicad_sexpr::invalid;

pub(super) fn encode(spec: &Spec, lands: &[Land]) -> io::Result<String> {
    let first = lands
        .iter()
        .find(|land| matches!(land.number.as_str(), "1" | "A1"))
        .ok_or_else(|| invalid("Missing footprint pin 1 or A1."))?;
    let mut out = String::new();
    header(&mut out, spec, lands, first).map_err(io::Error::other)?;
    outline(&mut out, spec, first).map_err(io::Error::other)?;
    for land in lands {
        pad(&mut out, spec, land).map_err(io::Error::other)?;
    }
    out.push_str(")\n");
    Ok(out)
}

const fn family_name(family: Family) -> &'static str {
    match family {
        Family::Dip => "DIP",
        Family::Sip => "SIP",
        Family::Zip => "ZIP",
        Family::Pga => "PGA",
        Family::Spga => "SPGA",
        Family::Sop => "SOP",
        Family::Lcc => "LCC",
        Family::Qfp => "QFP",
        Family::Bga => "BGA",
        Family::Sbga => "SBGA",
    }
}

fn header(out: &mut String, spec: &Spec, lands: &[Land], first: &Land) -> fmt::Result {
    let name = &spec.name;
    let family = family_name(spec.family);
    // Keep the silk reference and pin-one dot beyond the entire land envelope.
    // The dot follows pin one even for reversed single-row and zigzag parts.
    let mut right = spec.body_width / 2.0;
    let mut bottom = spec.body_length / 2.0;
    for land in lands {
        let (width, length) = if land.angle == 0 {
            (spec.pad_width, spec.pad_length)
        } else {
            (spec.pad_length, spec.pad_width)
        };
        right = right.max(land.x.abs() + width / 2.0);
        bottom = bottom.max(land.y.abs() + length / 2.0);
    }
    let y = bottom + 1.5;
    let x = if first.x > 0.0 {
        right + 0.6
    } else {
        -right - 0.6
    };
    let attr = if spec.family.through_hole() {
        "through_hole"
    } else {
        "smd"
    };
    // User fields survive library upgrades. A standalone (height ...) token
    // isn't a valid footprint record in KiCad 10.
    writeln!(
        out,
        r#"(footprint "{name}"
  (version 20240108)
  (generator "TIARA")
  (layer "F.Cu")
  (descr "{family}, {} pins, {} x {} mm body")
  (tags "{family}")
  (property "Reference" "REF**" (at 0 -{y:.6}) (layer "F.SilkS")
    (effects (font (size 1 1) (thickness 0.15))))
  (property "Value" "{name}" (at 0 {y:.6}) (layer "F.Fab")
    (effects (font (size 1 1) (thickness 0.15))))
  (property "Body Height (mm)" "{}" (at 0 0) (layer "F.Fab") (hide yes)
    (effects (font (size 1 1) (thickness 0.15))))
  (attr {attr})
  (fp_circle (center {x:.6} {:.6}) (end {:.6} {:.6})
    (stroke (width 0.1) (type solid)) (fill solid) (layer "F.SilkS"))"#,
        lands.len(),
        spec.body_width,
        spec.body_length,
        spec.height,
        first.y,
        x + 0.2,
        first.y
    )
}

const FAB: &str = r#"(stroke (width 0.1) (type solid)) (layer "F.Fab")"#;

fn line(out: &mut String, [x, y]: [f64; 2], [u, v]: [f64; 2]) -> fmt::Result {
    writeln!(
        out,
        "  (fp_line (start {x:.6} {y:.6}) (end {u:.6} {v:.6}) {FAB})"
    )
}

// Odd nanometre dimensions cannot be split symmetrically on KiCad's grid.
// Put the extra nanometre on one side so the finished body has the right size.
fn edges(size: f64, sign: f64) -> [f64; 2] {
    let half = (size * 1_000_000.0).round() / 2.0;
    [
        -sign * half.ceil() / 1_000_000.0,
        sign * half.floor() / 1_000_000.0,
    ]
}

fn outline(out: &mut String, spec: &Spec, first: &Land) -> fmt::Result {
    // Reflect the clipped corner with pin one. A dual row has a semicircular
    // notch centred in its top edge instead.
    let notch = matches!(spec.family, Family::Dip | Family::Sop);
    let sx = if !notch && first.x > 0.0 { -1.0 } else { 1.0 };
    let sy = if !notch && first.y > 0.0 { -1.0 } else { 1.0 };
    let [x0, x1] = edges(spec.body_width, sx);
    let [y0, y1] = edges(spec.body_length, sy);
    let mark = spec.mark;
    let left = [x0, y0];
    let right = [x1, y0];
    line(out, right, [x1, y1])?;
    line(out, [x1, y1], [x0, y1])?;
    if mark == 0.0 {
        line(out, [x0, y1], left)?;
        line(out, left, right)
    } else if notch {
        line(out, [x0, y1], left)?;
        line(out, left, [-mark, y0])?;
        writeln!(
            out,
            "  (fp_arc (start -{mark} {y0:.6}) (mid 0 {:.6}) (end {mark} {y0:.6}) {FAB})",
            mark + y0
        )?;
        if mark < x1 {
            line(out, [mark, y0], right)?;
        }
        Ok(())
    } else {
        let side = [x0, sy.mul_add(mark, y0)];
        let top = [sx.mul_add(mark, x0), y0];
        line(out, [x0, y1], side)?;
        line(out, side, top)?;
        line(out, top, right)
    }
}

fn pad(out: &mut String, spec: &Spec, land: &Land) -> fmt::Result {
    let (kind, layers) = if spec.family.through_hole() {
        ("thru_hole", r#""*.Cu" "*.Mask""#)
    } else {
        ("smd", r#""F.Cu" "F.Mask" "F.Paste""#)
    };
    let shape = match spec.shape {
        Shape::Round => "circle",
        Shape::Square | Shape::Rect => "rect",
        Shape::Octagon | Shape::RoundRect => "roundrect",
    };
    write!(
        out,
        r#"  (pad "{}" {kind} {shape} (at {} {} {}) (size {} {})"#,
        land.number, land.x, land.y, land.angle, spec.pad_width, spec.pad_length
    )?;
    if spec.family.through_hole() {
        let w = spec.drill_width;
        let h = spec.drill_length;
        if (w - h).abs() < f64::EPSILON {
            write!(out, " (drill {w})")?;
        } else {
            write!(out, " (drill oval {w} {h})")?;
        }
    }
    write!(out, " (layers {layers})")?;
    match spec.shape {
        Shape::Octagon => {
            // Equal edge lengths when the corner cut is 1 - 1/sqrt(2).
            out.push_str(" (roundrect_rratio 0) (chamfer_ratio 0.2928932188) (chamfer top_left top_right bottom_left bottom_right)");
        }
        Shape::RoundRect => out.push_str(" (roundrect_rratio 0.25)"),
        Shape::Round | Shape::Square | Shape::Rect => {}
    }
    writeln!(out, ")")
}
