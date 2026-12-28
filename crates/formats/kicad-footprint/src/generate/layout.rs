//! Geometry is in the top view. All collision tests use the centres and
//! dimensions actually written to the file, including half-nm tie rounding.
use super::{Family, Land, Numbering, Shape, Spec};
use std::io::Result;
use tiara_kicad_sexpr::invalid;

#[cfg(test)]
mod tests;

mod checks;
use checks::{check_pair, validate};

const NM: f64 = 1_000_000.0;

fn nm(mm: f64) -> f64 {
    (mm * NM).round()
}

fn centred(index: u32, count: u32, pitch: f64) -> f64 {
    // Do the multiplication in integer nanometres. Odd spans put each end
    // half a nanometre from the nearest point of the output grid.
    ((f64::from(index) - f64::from(count - 1) / 2.0) * nm(pitch)).round() / NM
}

pub(super) fn layout(spec: &Spec) -> Result<Vec<Land>> {
    validate(spec)?;
    let mut pads = match spec.family {
        Family::Dip | Family::Sop | Family::Qfp | Family::Lcc => perimeter(spec)?,
        _ => array(spec)?,
    };
    if spec.numbering == Numbering::Numeric {
        for (index, pad) in pads.iter_mut().enumerate() {
            pad.number = (index + 1).to_string();
        }
    }
    Ok(pads)
}

fn perimeter(spec: &Spec) -> Result<Vec<Land>> {
    let quad = matches!(spec.family, Family::Qfp | Family::Lcc);
    let half_x = (nm(if quad { spec.span_x } else { spec.pitch_x }) / 2.0).round() / NM;
    let half_y = (nm(spec.span_y) / 2.0).round() / NM;
    let mut pads = Vec::new();
    // Walk down the left edge, across the bottom, up the right, and
    // finally across the top. Corner pads are on perpendicular axes.
    let mut starts = Vec::new();
    for side in 0..4 {
        let horizontal = side % 2 == 1;
        if horizontal && !quad {
            continue;
        }
        let start = pads.len();
        starts.push(start);
        let (count, pitch) = if horizontal {
            (spec.columns, spec.pitch_x)
        } else {
            (spec.rows, spec.pitch_y)
        };
        let sign = if side < 2 { 1.0 } else { -1.0 };
        for index in 0..count {
            let along = sign * centred(index, count, pitch);
            let (x, y, angle) = if horizontal {
                (along, sign * half_y, 90)
            } else {
                (-sign * half_x, along, 0)
            };
            pads.push(Land {
                number: String::new(),
                x,
                y,
                angle,
            });
        }
    }
    // Side centres lie inside the perpendicular spans. The closest pairs
    // are consecutive around the perimeter and aligned on opposite sides.
    for pair in pads.windows(2) {
        check_pair(spec, &pair[0], &pair[1])?;
    }
    check_pair(spec, &pads[pads.len() - 1], &pads[0])?;
    if quad {
        check_pair(spec, &pads[0], &pads[starts[3] - 1])?;
        check_pair(spec, &pads[starts[1]], &pads[pads.len() - 1])?;
    }
    if spec.clockwise {
        // Pin 1 stays at the upper left in both numbering directions.
        pads[1..].reverse();
    }
    Ok(pads)
}

fn grid_name(mut row: u32, column: u32) -> String {
    // A…Y, AA…AY, BA… without the six ambiguous row letters.
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPRTUVWY";
    let mut name = (column + 1).to_string();
    loop {
        name.insert(0, char::from(LETTERS[(row % 20) as usize]));
        if row < 20 {
            return name;
        }
        row = row / 20 - 1;
    }
}

fn array(spec: &Spec) -> Result<Vec<Land>> {
    let staggered = matches!(spec.family, Family::Spga | Family::Sbga | Family::Zip);
    let across = spec.family.grid() && spec.clockwise;
    let (outer, inner) = if across {
        (spec.rows, spec.columns)
    } else {
        (spec.columns, spec.rows)
    };
    let stride = inner as usize;
    let mut cells = Vec::with_capacity((outer * inner) as usize);
    for line in 0..outer {
        for slot in 0..inner {
            if staggered && (line + slot) % 2 == 1 {
                cells.push(None);
                continue;
            }
            let (row, column) = if across { (line, slot) } else { (slot, line) };
            let pad = Land {
                number: if spec.numbering == Numbering::Grid {
                    grid_name(row, column)
                } else {
                    String::new()
                },
                x: centred(column, spec.columns, spec.pitch_x),
                y: centred(row, spec.rows, spec.pitch_y),
                angle: 0,
            };
            // Only nearest axial neighbours and both staggered diagonals
            // can be the first contact. The lattice has at most 2 cells
            // per land, so even the densest supported array is linear.
            let step = if staggered { 2 } else { 1 };
            let index = cells.len();
            let neighbour = |distance: usize| -> Result<()> {
                if let Some(other) = &cells[index - distance] {
                    check_pair(spec, other, &pad)?;
                }
                Ok(())
            };
            if slot >= step {
                neighbour(step as usize)?;
            }
            if line >= step {
                neighbour(stride * step as usize)?;
            }
            if staggered && line > 0 {
                if slot > 0 {
                    neighbour(stride + 1)?;
                }
                if slot + 1 < inner {
                    neighbour(stride - 1)?;
                }
            }
            cells.push(Some(pad));
        }
    }
    let mut pads: Vec<_> = cells.into_iter().flatten().collect();
    if !spec.family.grid() && spec.clockwise {
        pads.reverse();
    }
    Ok(pads)
}
