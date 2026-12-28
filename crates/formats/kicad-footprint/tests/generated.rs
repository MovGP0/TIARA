//! Round-trip complete libraries through our editor and, when available,
//! through an independent `KiCad` installation.
use std::collections::BTreeSet;
use std::fs;
use std::process::Command;
use tiara_format_kicad_footprint::{
    Footprints, edit,
    generate::{Family, Numbering, Shape, Spec, Unit, footprint},
    geometry,
};
use tiara_format_ports::Import;
use tiara_kicad_sexpr::parse;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn sample(family: Family) -> Spec {
    let (body, pins, pitch, size, shape) = match family {
        Family::Dip => ([6.35, 10.16], [2, 4], [7.62, 2.54], [1.6; 2], Shape::Round),
        Family::Sip => ([20.32, 2.54], [8, 1], [2.54, 0.0], [1.6; 2], Shape::Square),
        Family::Zip => (
            [10.16, 5.08],
            [8, 2],
            [1.27, 2.54],
            [1.6; 2],
            Shape::Octagon,
        ),
        Family::Pga => ([12.7; 2], [5; 2], [2.54; 2], [1.6; 2], Shape::Round),
        Family::Spga => ([12.6; 2], [7; 2], [1.8; 2], [1.6; 2], Shape::Round),
        Family::Sop => (
            [3.9, 4.9],
            [2, 4],
            [5.4, 1.27],
            [1.5, 0.6],
            Shape::RoundRect,
        ),
        Family::Lcc => ([7.0; 2], [8; 2], [0.8; 2], [1.5, 0.45], Shape::Rect),
        Family::Qfp => ([7.0; 2], [8; 2], [0.8; 2], [1.5, 0.45], Shape::RoundRect),
        Family::Bga => ([6.0; 2], [5; 2], [1.0; 2], [0.5; 2], Shape::Round),
        Family::Sbga => ([6.0; 2], [7; 2], [0.8; 2], [0.5; 2], Shape::Round),
    };
    let span = if matches!(family, Family::Qfp | Family::Lcc) {
        8.5
    } else {
        0.0
    };
    let drill = if family.through_hole() { 0.8 } else { 0.0 };
    Spec {
        name: format!("Example_{family:?}"),
        family,
        unit: Unit::Mm,
        body_width: body[0],
        body_length: body[1],
        height: 1.75,
        mark: 0.5,
        columns: pins[0],
        rows: pins[1],
        pitch_x: pitch[0],
        pitch_y: pitch[1],
        span_x: span,
        span_y: span,
        pad_width: size[0],
        pad_length: size[1],
        shape,
        drill_width: drill,
        drill_length: if family == Family::Sip { 1.0 } else { drill },
        numbering: if family.grid() {
            Numbering::Grid
        } else {
            Numbering::Numeric
        },
        clockwise: false,
    }
}

const FAMILIES: [Family; 10] = [
    Family::Dip,
    Family::Sip,
    Family::Zip,
    Family::Pga,
    Family::Spga,
    Family::Sop,
    Family::Lcc,
    Family::Qfp,
    Family::Bga,
    Family::Sbga,
];

fn check_drawing(spec: &Spec, data: &[u8]) -> Result<()> {
    let root = parse(data, "footprint")?;
    geometry::geometry(&root)?;
    let notch = matches!(spec.family, Family::Dip | Family::Sop);
    assert_eq!(root.children("fp_arc").count(), usize::from(notch));
    assert_eq!(root.children("fp_line").count(), 5);
    for (axis, extent) in [(1, spec.body_width), (2, spec.body_length)] {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for line in root.children("fp_line") {
            assert_eq!(line.value("layer"), Some("F.Fab"));
            for key in ["start", "end"] {
                let point = line.need(key)?.number(axis)?;
                min = min.min(point);
                max = max.max(point);
            }
        }
        assert!((max - min - extent).abs() < 1e-8);
    }
    let dot = root.need("fp_circle")?;
    assert_eq!(dot.value("layer"), Some("F.SilkS"));
    let first = root
        .children("pad")
        .find(|p| matches!(p.at(1), Some("1" | "A1")))
        .ok_or("Missing pin one")?
        .need("at")?;
    let center = dot.need("center")?;
    assert!((first.number(2)? - center.number(2)?).abs() < 1e-8);
    assert!(center.number(1)?.abs() > spec.body_width / 2.0);
    assert_eq!(center.number(1)? > 0.0, first.number(1)? > 0.0);
    if spec.shape == Shape::Octagon {
        for pad in root.children("pad") {
            assert_eq!(pad.need("chamfer")?.items().len(), 5);
            let cut = pad.need("chamfer_ratio")?.number(1)?;
            assert!((cut - (1.0 - std::f64::consts::FRAC_1_SQRT_2)).abs() < 1e-9);
        }
    }
    Ok(())
}

#[test]
fn editor_can_rewrite_every_record_and_reverse_a_pad_edit() -> Result<()> {
    for spec in FAMILIES.map(sample) {
        let source = footprint(&spec)?;
        check_drawing(&spec, source.as_bytes())?;
        let package = Footprints.import(source.as_bytes())?;
        let count = match spec.family {
            Family::Qfp | Family::Lcc => 32,
            Family::Bga | Family::Sbga | Family::Pga | Family::Spga => 25,
            _ => 8,
        };
        assert_eq!(package.name, spec.name);
        assert_eq!(package.pads.len(), count);
        let mut numbers = BTreeSet::new();
        for pad in &package.pads {
            assert!(numbers.insert(&pad.number));
            assert_eq!(pad.size_mm, [spec.pad_width, spec.pad_length]);
            match spec.shape {
                Shape::Octagon => assert!(pad.has_shape_overrides),
                Shape::Round => assert_eq!(pad.shape, "circle"),
                Shape::Square | Shape::Rect => assert_eq!(pad.shape, "rect"),
                Shape::RoundRect => {
                    let radius = spec.pad_width.min(spec.pad_length) / 4.0;
                    assert_eq!(pad.corner_radius_mm, Some(radius));
                }
            }
            if spec.family.through_hole() {
                assert_eq!(pad.kind, "thru_hole");
                assert_eq!(pad.layers, ["*.Cu", "*.Mask"]);
                assert_eq!(pad.drill_mm, Some([spec.drill_width, spec.drill_length]));
            } else {
                assert_eq!(pad.kind, "smd");
                assert_eq!(pad.layers, ["F.Cu", "F.Mask", "F.Paste"]);
                assert_eq!(pad.drill_mm, None);
            }
        }
        let records = edit::records(&source, false)?;
        let changes: Vec<_> = records
            .iter()
            .map(|record| edit::Change {
                index: Some(record.index),
                text: record.text.clone(),
            })
            .collect();
        assert_eq!(edit::apply(&source, false, &changes)?, source);
        let pad = records.iter().find(|r| r.tag == "pad").ok_or("No pad")?;
        let change = |text| edit::Change {
            index: Some(pad.index),
            text,
        };
        let original = parse(pad.text.as_bytes(), "pad")?;
        let x = original.need("at")?.require(1)?;
        let moved = pad.text.replacen(&format!("(at {x} "), "(at 2 ", 1);
        let edited = edit::apply(&source, false, &[change(moved)])?;
        assert_ne!(edited, source);
        assert_eq!(
            edit::apply(&edited, false, &[change(pad.text.clone())])?,
            source
        );
    }
    Ok(())
}

#[test]
fn odd_nanometre_body_dimensions_are_not_rounded_twice() -> Result<()> {
    let mut spec = sample(Family::Dip);
    spec.body_width = 6.350_001;
    spec.body_length = 10.160_003;
    check_drawing(&spec, footprint(&spec)?.as_bytes())
}

#[test]
fn pin_one_marker_follows_reversed_zip_and_body_mark_is_optional() -> Result<()> {
    let mut spec = sample(Family::Zip);
    spec.clockwise = true;
    check_drawing(&spec, footprint(&spec)?.as_bytes())?;
    for family in [Family::Dip, Family::Zip] {
        let mut spec = sample(family);
        spec.mark = 0.0;
        let root = parse(footprint(&spec)?.as_bytes(), "footprint")?;
        assert_eq!(root.children("fp_line").count(), 4);
        assert!(root.child("fp_arc").is_none());
        assert!(root.child("fp_circle").is_some());
    }
    Ok(())
}

#[test]
fn installed_kicad_resaves_all_families_without_changing_copper() -> Result<()> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let dir = std::env::temp_dir().join(format!("tiara-fp-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let result = (|| -> Result<()> {
        let input = dir.join("Input.pretty");
        let output = dir.join("Saved.pretty");
        fs::create_dir(&input)?;
        let specs = FAMILIES.map(sample);
        let path = |spec: &Spec| format!("{}.kicad_mod", spec.name);
        for spec in &specs {
            fs::write(input.join(path(spec)), footprint(spec)?)?;
        }
        let status = Command::new(cli)
            .args(["fp", "upgrade", "--force", "--output"])
            .arg(&output)
            .arg(&input)
            .output()?;
        if !status.status.success() {
            return Err(format!(
                "KiCad footprint upgrade failed: {} {}",
                String::from_utf8_lossy(&status.stdout),
                String::from_utf8_lossy(&status.stderr)
            )
            .into());
        }
        for spec in &specs {
            let bytes = fs::read(output.join(path(spec)))?;
            check_drawing(spec, &bytes)?;
            let mut before = Footprints.import(&fs::read(input.join(path(spec)))?)?;
            let mut after = Footprints.import(&bytes)?;
            assert_eq!(after.name, spec.name);
            assert!(
                after
                    .fields
                    .iter()
                    .any(|f| f.name == "Body Height (mm)" && f.value == "1.75")
            );
            // KiCad sorts pads by natural terminal order on save.
            before.pads.sort_by(|a, b| a.number.cmp(&b.number));
            after.pads.sort_by(|a, b| a.number.cmp(&b.number));
            assert_eq!(before.pads, after.pads, "{}", spec.name);
        }
        Ok(())
    })();
    fs::remove_dir_all(&dir)?;
    result
}
