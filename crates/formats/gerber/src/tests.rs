use super::*;
use tiara_artwork::{ApertureShape, Primitive, PrimitivePolarity};

fn read(body: &str) -> io::Result<Artwork> {
    Gerber.import(format!("%FSLAX24Y24*%\n%MOMM*%\n%ADD10C,0.2*%\nD10*\n{body}\nM02*\n").as_bytes())
}

#[test]
fn modal_coordinates_and_ordered_clear_flashes_survive_mapping() -> io::Result<()> {
    let artwork = read("X10000Y20000D02*\nX30000D01*\n%LPC*%\nY40000D03*")?;
    let [
        Primitive::Stroke {
            start,
            end,
            width,
            polarity: PrimitivePolarity::Dark,
        },
        Primitive::Flash {
            position,
            polarity: PrimitivePolarity::Clear,
            ..
        },
    ] = artwork.primitives.as_slice()
    else {
        panic!("{artwork:?}");
    };
    assert!(
        (start.x - 1.0).abs() < 1e-8 && (end.y - 2.0).abs() < 1e-8 && (width - 0.2).abs() < 1e-8
    );
    assert!((position.x - 3.0).abs() < 1e-8 && (position.y - 4.0).abs() < 1e-8);
    assert!((artwork.bounds.min.x - 0.9).abs() < 1e-8 && (artwork.bounds.max.y - 4.1).abs() < 1e-8);
    Ok(())
}

#[test]
fn inches_convert_positions_and_pad_dimensions_to_mm() -> io::Result<()> {
    let artwork = Gerber
        .import(b"%FSLAX24Y24*%\n%MOIN*%\n%ADD10R,0.1X0.05*%\nD10*\nX10000Y-5000D03*\nM02*")?;
    let Primitive::Flash {
        position,
        aperture: ApertureShape::Rectangle { width, height },
        ..
    } = artwork.primitives[0]
    else {
        panic!("{artwork:?}");
    };
    assert!(
        (position.x - 25.4).abs() < 1e-8 && (position.y + 12.7).abs() < 1e-8,
        "{artwork:?}"
    );
    assert!(
        (width - 2.54).abs() < 1e-8 && (height - 1.27).abs() < 1e-8,
        "{artwork:?}"
    );
    Ok(())
}

#[test]
fn malformed_and_unsupported_layers_cannot_publish_partial_drawings() {
    assert!(Gerber.import(b"not a layer").is_err());
    for bad in [
        "",
        "D99*\nX10000Y10000D03*",
        "G36*\nX10000Y10000D02*",
        "%ADD11C,1X0.5*%\nD11*\nX10000Y10000D03*",
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
}

#[test]
fn arc_endpoints_and_region_paths_keep_their_order() -> io::Result<()> {
    let artwork = read(
        "G75*\nX10000Y0D02*\nG03*\nX0Y10000I-10000J0D01*\nG01*\nG36*\nX0Y0D02*\nX20000Y0D01*\nX20000Y20000D01*\nX0Y0D01*\nG37*",
    )?;
    let (last, arc) = artwork.primitives.split_last().unwrap();
    let Primitive::Region { points, .. } = last else {
        panic!("expected a region");
    };
    assert_eq!(points.len(), 4);
    assert_eq!(points[0], points[3]);
    assert!(arc.len() >= 18);
    for mark in arc {
        let Primitive::Stroke { start, end, .. } = mark else {
            panic!("expected arc chords");
        };
        for point in [start, end] {
            assert!((point.x.hypot(point.y) - 1.0).abs() < 1e-8);
        }
    }
    Ok(())
}
