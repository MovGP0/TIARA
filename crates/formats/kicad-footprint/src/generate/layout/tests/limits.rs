use super::{Family, Numbering, Shape, Unit, example, layout};
use std::io::Result;

#[test]
fn rejects_wrong_topologies_body_limits_and_labels() {
    for (family, columns, rows) in [
        (Family::Dip, 1, 2),
        (Family::Sip, 4, 2),
        (Family::Zip, 5, 1),
        (Family::Sop, 2, 0),
        (Family::Pga, 1, 3),
        (Family::Qfp, 0, 3),
        (Family::Sbga, 3, 1),
    ] {
        let mut spec = example(family);
        spec.columns = columns;
        spec.rows = rows;
        assert!(layout(&spec).is_err());
    }
    let mut spec = example(Family::Qfp);
    spec.numbering = Numbering::Grid;
    assert!(layout(&spec).is_err());
    spec.numbering = Numbering::Numeric;
    spec.span_x = 3.0;
    assert!(layout(&spec).is_err());
    spec.span_x = 7.5;
    spec.body_length = 2.0;
    assert!(layout(&spec).is_err());
    let mut other = example(Family::Dip);
    other.mark = 0.0;
    assert!(layout(&other).is_ok());
    other.mark = other.body_width / 2.0;
    assert!(layout(&other).is_err());
    other.mark = 1.0;
    other.height = 0.0;
    assert!(layout(&other).is_err());
    for input in [f64::NAN, f64::INFINITY, -1.0, 1000.01] {
        let mut invalid = example(Family::Sip);
        invalid.pitch_x = input;
        assert!(invalid.millimetres().is_err());
    }
}

#[test]
fn rejects_drill_breakout_and_wrong_pad_technology() {
    let mut spec = example(Family::Dip);
    spec.shape = Shape::Octagon;
    spec.drill_length = 1.1;
    assert!(layout(&spec).is_ok());
    spec.drill_length = spec.pad_length;
    assert!(layout(&spec).is_err());
    spec.drill_length = 0.0;
    assert!(layout(&spec).is_err());
    spec.drill_length = 0.8;
    spec.pad_length = 1.8;
    assert!(layout(&spec).is_err());
    spec.pad_length = spec.pad_width;
    spec.shape = Shape::Rect;
    assert!(layout(&spec).is_err());
    let mut surface = example(Family::Sop);
    surface.drill_length = 0.1;
    assert!(layout(&surface).is_err());
    surface.drill_length = 0.0;
    surface.pad_width = surface.pad_length;
    surface.shape = Shape::Square;
    assert!(layout(&surface).is_err());
}

#[test]
fn contacts_are_checked_on_actual_shapes_and_both_lattice_axes() {
    let mut spec = example(Family::Spga);
    spec.pitch_x = 1.2;
    spec.pitch_y = 1.2;
    // 1.2 mm diagonal steps clear 1.6 mm circles and regular octagons,
    // but their axis-aligned bounding boxes do intersect.
    assert!(layout(&spec).is_ok());
    spec.shape = Shape::Square;
    assert!(layout(&spec).is_err());
    spec.shape = Shape::Octagon;
    assert!(layout(&spec).is_ok());
    spec.pitch_x = 1.1;
    spec.pitch_y = 1.1;
    assert!(layout(&spec).is_err());
    spec.shape = Shape::Round;
    assert!(layout(&spec).is_err());
    for (x, y) in [(0.8, 2.0), (2.0, 0.8)] {
        spec.pitch_x = x;
        spec.pitch_y = y;
        assert!(layout(&spec).is_err());
    }
    // Same-row neighbours in a ZIP can touch despite a large row gap.
    let mut zip = example(Family::Zip);
    zip.pitch_x = 0.8;
    assert!(layout(&zip).is_err());
}

#[test]
fn rotated_corner_contact_and_opposite_rows_are_checked() {
    let mut quad = example(Family::Qfp);
    // Opposite edge centre spacings 3 and 2.5. Both terminal corner
    // separations are 1 mm, vs half-widths 0.75 + 0.30.
    quad.span_x = 5.0;
    quad.span_y = 4.5;
    assert!(layout(&quad).is_err());
    quad.shape = Shape::RoundRect;
    assert!(layout(&quad).is_ok());
    quad.span_x = 4.8;
    assert!(layout(&quad).is_err());
    quad.columns = 1;
    quad.pad_width = 5.0;
    quad.span_y = 10.0;
    assert!(layout(&quad).is_err());
    let mut dual = example(Family::Dip);
    dual.pitch_x = dual.pad_width;
    assert!(layout(&dual).is_err());
}

#[test]
fn mil_dimensions_and_pitch_contacts_use_output_precision() -> Result<()> {
    let mut spec = example(Family::Dip);
    spec.unit = Unit::Mil;
    spec.body_width = 270.0;
    spec.body_length = 400.0;
    spec.rows = 7;
    spec.pitch_y = 50.0;
    spec.pitch_x = 160.0;
    spec.pad_width = 40.0;
    spec.pad_length = 40.0;
    spec.drill_width = 20.0;
    spec.drill_length = 20.0;
    let pads = layout(&spec.millimetres()?)?;
    assert_eq!(pads.len(), 14);
    super::position(&pads[0], "1", -2.032, -3.81, 0);
    super::position(&pads[7], "8", 2.032, 3.81, 0);

    let mut spec = example(Family::Sip);
    spec.pitch_x = 1.600_000_49;
    assert!(layout(&spec.millimetres()?).is_err());
    spec.pitch_x = 1.600_000_51;
    spec.columns = 4;
    let rounded = layout(&spec.millimetres()?)?;
    super::position(&rounded[0], "1", -2.400_002, 0.0, 0);
    super::position(&rounded[3], "4", 2.400_002, 0.0, 0);
    Ok(())
}
