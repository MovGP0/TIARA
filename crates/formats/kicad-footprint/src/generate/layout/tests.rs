use super::{Family, Land, Numbering, Shape, Spec, layout};
use crate::generate::Unit;
use std::io::Result;

mod limits;

fn example(family: Family) -> Spec {
    let (columns, rows, pitch_x, pitch_y) = match family {
        Family::Dip | Family::Sop => (2, 4, 7.62, 2.54),
        Family::Sip => (5, 1, 2.54, 0.0),
        Family::Zip => (5, 2, 1.27, 2.54),
        Family::Qfp | Family::Lcc => (4, 3, 1.0, 1.25),
        _ => (3, 4, 2.54, 2.0),
    };
    let drill = if family.through_hole() { 0.8 } else { 0.0 };
    let (pad_width, pad_length, shape) = if family.through_hole() {
        (1.6, 1.6, Shape::Round)
    } else if family.grid() {
        (0.75, 0.75, Shape::Round)
    } else {
        (1.5, 0.6, Shape::Rect)
    };
    Spec {
        name: "Synthetic".into(),
        family,
        unit: Unit::Mm,
        body_width: if family == Family::Sip { 12.7 } else { 6.35 },
        body_length: 10.16,
        height: 2.0,
        mark: 0.5,
        columns,
        rows,
        pitch_x,
        pitch_y,
        span_x: 7.5,
        span_y: 11.0,
        pad_width,
        pad_length,
        shape,
        drill_width: drill,
        drill_length: drill,
        numbering: Numbering::Numeric,
        clockwise: false,
    }
}

fn position(pad: &Land, number: &str, x: f64, y: f64, angle: i16) {
    assert_eq!(pad.number, number);
    assert!((pad.x - x).abs() < 1e-9, "{pad:?} expected x={x}");
    assert!((pad.y - y).abs() < 1e-9, "{pad:?} expected y={y}");
    assert_eq!(pad.angle, angle);
}

#[test]
fn dual_and_quad_keep_pin_one_when_reversing() -> Result<()> {
    for family in [Family::Dip, Family::Sop, Family::Lcc, Family::Qfp] {
        let mut spec = example(family);
        let pads = layout(&spec)?;
        if matches!(family, Family::Dip | Family::Sop) {
            assert_eq!(pads.len(), 8);
            position(&pads[0], "1", -3.81, -3.81, 0);
            position(&pads[3], "4", -3.81, 3.81, 0);
            position(&pads[4], "5", 3.81, 3.81, 0);
            position(&pads[7], "8", 3.81, -3.81, 0);
        } else {
            assert_eq!(pads.len(), 14);
            position(&pads[0], "1", -3.75, -1.25, 0);
            position(&pads[2], "3", -3.75, 1.25, 0);
            position(&pads[3], "4", -1.5, 5.5, 90);
            position(&pads[6], "7", 1.5, 5.5, 90);
            position(&pads[7], "8", 3.75, 1.25, 0);
            position(&pads[10], "11", 1.5, -5.5, 90);
            position(&pads[13], "14", -1.5, -5.5, 90);
        }
        spec.clockwise = true;
        let reversed = layout(&spec)?;
        for (index, pad) in reversed.iter().enumerate() {
            let at = &pads[(pads.len() - index) % pads.len()];
            position(pad, &(index + 1).to_string(), at.x, at.y, at.angle);
        }
    }
    Ok(())
}

#[test]
fn sip_and_zip_count_sequential_pins_not_pairs() -> Result<()> {
    for family in [Family::Sip, Family::Zip] {
        let mut spec = example(family);
        let pads = layout(&spec)?;
        assert_eq!(pads.len(), 5);
        let horizontal = spec.pitch_x;
        let vertical = spec.pitch_y / 2.0;
        position(&pads[0], "1", -2.0 * horizontal, -vertical, 0);
        position(&pads[1], "2", -horizontal, vertical, 0);
        position(&pads[2], "3", 0.0, -vertical, 0);
        spec.clockwise = true;
        let reversed = layout(&spec)?;
        position(&reversed[0], "1", 2.0 * horizontal, -vertical, 0);
        position(&reversed[4], "5", -2.0 * horizontal, -vertical, 0);
    }
    Ok(())
}

#[test]
fn arrays_use_physical_grid_indices_even_for_skipped_sites() -> Result<()> {
    for family in [Family::Pga, Family::Bga, Family::Spga, Family::Sbga] {
        let staggered = matches!(family, Family::Spga | Family::Sbga);
        let mut spec = example(family);
        let pads = layout(&spec)?;
        assert_eq!(pads.len(), if staggered { 6 } else { 12 });
        position(&pads[0], "1", -2.54, -3.0, 0);
        position(&pads[1], "2", -2.54, if staggered { 1.0 } else { -1.0 }, 0);
        spec.clockwise = true;
        let across = layout(&spec)?;
        position(&across[1], "2", if staggered { 2.54 } else { 0.0 }, -3.0, 0);
        spec.numbering = Numbering::Grid;
        let grid = layout(&spec)?;
        position(&grid[0], "A1", -2.54, -3.0, 0);
        if staggered {
            position(&grid[1], "A3", 2.54, -3.0, 0);
            position(&grid[2], "B2", 0.0, -1.0, 0);
            position(&grid[5], "D2", 0.0, 3.0, 0);
        } else {
            position(&grid[1], "A2", 0.0, -3.0, 0);
            position(&grid[11], "D3", 2.54, 3.0, 0);
        }
    }
    Ok(())
}

#[test]
fn largest_array_uses_unambiguous_multiletter_coordinates() -> Result<()> {
    let mut spec = example(Family::Bga);
    spec.numbering = Numbering::Grid;
    spec.body_width = 70.0;
    spec.body_length = 70.0;
    spec.columns = 64;
    spec.rows = 64;
    spec.pitch_x = 1.0;
    spec.pitch_y = 1.0;
    let grid = layout(&spec)?;
    assert_eq!(grid.len(), 4096);
    for (row, want) in [
        (7, "H1"),
        (8, "J1"),
        (13, "P1"),
        (14, "R1"),
        (15, "T1"),
        (19, "Y1"),
        (20, "AA1"),
        (40, "BA1"),
    ] {
        assert_eq!(grid[row].number, want);
    }
    position(&grid[4095], "CD64", 31.5, 31.5, 0);
    spec.columns = 65;
    assert!(layout(&spec).is_err());
    spec.columns = u32::MAX;
    spec.rows = u32::MAX;
    assert!(layout(&spec).is_err());
    Ok(())
}
