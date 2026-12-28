use super::{Family, Numbering, Shape, Spec, Unit, footprint};

fn dip() -> Spec {
    Spec {
        name: "DIP-14_0.3in".into(),
        family: Family::Dip,
        unit: Unit::Mil,
        body_width: 250.0,
        body_length: 750.0,
        height: 150.0,
        mark: 40.0,
        columns: 2,
        rows: 7,
        pitch_x: 300.0,
        pitch_y: 100.0,
        span_x: 0.0,
        span_y: 0.0,
        pad_width: 60.0,
        pad_length: 60.0,
        shape: Shape::Round,
        drill_width: 32.0,
        drill_length: 32.0,
        numbering: Numbering::Numeric,
        clockwise: false,
    }
}

#[test]
fn identical_dimensions_in_mils_and_mm_produce_identical_files() -> std::io::Result<()> {
    let metric = Spec {
        unit: Unit::Mm,
        body_width: 6.35,
        body_length: 19.05,
        height: 3.81,
        mark: 1.016,
        pitch_x: 7.62,
        pitch_y: 2.54,
        pad_width: 1.524,
        pad_length: 1.524,
        drill_width: 0.8128,
        drill_length: 0.8128,
        ..dip()
    };
    assert_eq!(footprint(&metric)?, footprint(&dip())?);
    Ok(())
}

#[test]
fn refuse_out_of_range_input_before_layout() {
    for height in [-1.0, f64::INFINITY, f64::NAN, 0.000_001, 50_000.0] {
        assert!(footprint(&Spec { height, ..dip() }).is_err());
    }
}

#[test]
fn name_is_safe_for_both_a_path_component_and_a_quoted_atom() -> std::io::Result<()> {
    let mut spec = dip();
    assert_eq!(spec.filename()?, "DIP-14_0.3in.kicad_mod");
    for name in [
        "",
        ".",
        "..",
        ".hidden",
        "../escape",
        r"..\escape",
        "part.",
        "part/name",
        "part:name",
        "Bad\"quote",
        "A\nB",
        "COM2",
        "con",
        "NUL.Part",
        "lpt9.foo",
        &"x".repeat(129),
    ] {
        name.clone_into(&mut spec.name);
        assert!(spec.filename().is_err(), "{name:?}");
        assert!(footprint(&spec).is_err(), "{name:?}");
    }
    Ok(())
}
