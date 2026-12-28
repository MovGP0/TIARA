use super::{Family, Land, Numbering, Shape, Spec, invalid, nm};
use std::io::Result;

fn pad(spec: &Spec) -> Result<()> {
    let width = nm(spec.pad_width);
    let length = nm(spec.pad_length);
    if width <= 0.0 || length <= 0.0 {
        return Err(invalid("Pad width and length must be positive."));
    }
    if matches!(spec.shape, Shape::Round | Shape::Square | Shape::Octagon)
        && (width - length).abs() >= 1.0
    {
        return Err(invalid(
            "Round, square and octagonal pads require equal width and length.",
        ));
    }
    if spec.family.through_hole() {
        if !matches!(spec.shape, Shape::Round | Shape::Square | Shape::Octagon) {
            return Err(invalid(
                "Choose round, square or octagonal through-hole pads.",
            ));
        }
        // Every supported through-hole shape contains its inscribed circle,
        // which also encloses a centred oval drill of the same major diameter.
        if nm(spec.drill_width) <= 0.0
            || nm(spec.drill_length) <= 0.0
            || nm(spec.drill_width) >= width
            || nm(spec.drill_length) >= length
        {
            return Err(invalid(
                "Enter a positive drill width and length strictly smaller than the pad.",
            ));
        }
    } else {
        if !matches!(spec.shape, Shape::Round | Shape::Rect | Shape::RoundRect) {
            return Err(invalid(
                "Choose round, rectangular or rounded rectangular surface pads.",
            ));
        }
        if spec.drill_width > 0.0 || spec.drill_length > 0.0 {
            return Err(invalid("Surface pads must have zero drill dimensions."));
        }
    }
    Ok(())
}

pub(super) fn validate(spec: &Spec) -> Result<()> {
    // The caller has converted all values to mm, bounded them to 1000 mm
    // and rounded them to the output resolution.
    if nm(spec.body_width) <= 0.0 || nm(spec.body_length) <= 0.0 || nm(spec.height) <= 0.0 {
        return Err(invalid("Body width, length and height must be positive."));
    }
    if nm(spec.mark) * 2.0 >= nm(spec.body_width.min(spec.body_length)) {
        return Err(invalid(
            "Use zero for no orientation mark or less than half the shorter body side.",
        ));
    }
    pad(spec)?;
    if spec.numbering == Numbering::Grid && !spec.family.grid() {
        return Err(invalid("Lettered row numbering requires a grid package."));
    }
    if nm(spec.pitch_x) <= 0.0 || (spec.family != Family::Sip && nm(spec.pitch_y) <= 0.0) {
        return Err(invalid("Each active pitch must be positive."));
    }
    let (columns, rows) = (spec.columns, spec.rows);
    if !(1..=4096).contains(&columns) || !(1..=4096).contains(&rows) {
        return Err(invalid("Pin counts must be between 1 and 4096."));
    }
    let quad = matches!(spec.family, Family::Qfp | Family::Lcc);
    let count = match spec.family {
        Family::Dip | Family::Sop if columns != 2 => {
            return Err(invalid("Dual-row packages need two columns."));
        }
        Family::Sip if rows != 1 => return Err(invalid("SIP requires one row.")),
        Family::Zip if rows != 2 => return Err(invalid("ZIP requires two rows.")),
        Family::Sip | Family::Zip => columns,
        Family::Lcc | Family::Qfp => 2 * (columns + rows),
        family if family.grid() && columns.min(rows) < 2 => {
            return Err(invalid("Grid packages need at least two rows and columns."));
        }
        Family::Spga | Family::Sbga => (columns * rows).div_ceil(2),
        _ => columns * rows,
    };
    if !(2..=4096).contains(&count) {
        return Err(invalid("Choose a package with 2 to 4096 pads."));
    }
    let dual = matches!(spec.family, Family::Dip | Family::Sop);
    let extent_x = f64::from(columns - 1) * nm(spec.pitch_x);
    let extent_y = f64::from(rows - 1) * nm(spec.pitch_y);
    if !dual && extent_x > nm(spec.body_width) || extent_y > nm(spec.body_length) {
        return Err(invalid(
            "The pin centres along a side extend beyond the body. Check body size, count and pitch.",
        ));
    }
    if quad && (extent_x >= nm(spec.span_x) || extent_y >= nm(spec.span_y)) {
        return Err(invalid(
            "Each opposing pad span must exceed the pin-centre spread on the adjacent side.",
        ));
    }
    Ok(())
}

pub(super) fn check_pair(spec: &Spec, a: &Land, b: &Land) -> Result<()> {
    let width = nm(spec.pad_width);
    let length = nm(spec.pad_length);
    let dx = (nm(a.x) - nm(b.x)).abs();
    let dy = (nm(a.y) - nm(b.y)).abs();
    let (full_x, full_y) = if a.angle != b.angle {
        let mean = f64::midpoint(width, length);
        (mean, mean)
    } else if a.angle == 90 {
        (length, width)
    } else {
        (width, length)
    };
    if dx > full_x || dy > full_y {
        return Ok(());
    }
    // Minkowski sum of the two lands. Chamfers round inward to whole
    // nanometres so a marginal fit cannot turn into contact on export.
    let clear = match spec.shape {
        Shape::Round => dx.hypot(dy) > width,
        Shape::RoundRect => {
            let diameter = 2.0 * (width.min(length) / 4.0).floor();
            (dx - full_x + diameter)
                .max(0.0)
                .hypot((dy - full_y + diameter).max(0.0))
                > diameter
        }
        Shape::Octagon => dx + dy > 2.0 * (width - (width * 0.292_893_218_8).floor()),
        Shape::Rect | Shape::Square => false,
    };
    if !clear {
        return Err(invalid(
            "Pads overlap or touch. Increase pitch or span, or reduce pad dimensions.",
        ));
    }
    Ok(())
}
