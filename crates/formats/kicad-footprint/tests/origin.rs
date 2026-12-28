//! Synthetic library footprint with a rotated slot, local copper offset,
//! independent text angles, a keepout, and a model in the Y-up 3D frame.
use std::fs;
use std::process::Command;
use tiara_format_kicad_footprint::{Footprints, edit::recenter, geometry};
use tiara_format_ports::Import;
use tiara_kicad_sexpr::{Node, parse};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const ROTATED: &str = r#"(footprint "Rotated"
  (version 20240108)
  (generator "TIARA")
  (layer "F.Cu")
  (property "Reference" "U1" (at -1 -5 90) (layer "F.SilkS")
    (effects (font (size 1 1) (thickness 0.15))))
  (property "Value" "Rotated" (at 0 7) (layer "F.Fab")
    (effects (font (size 1 1) (thickness 0.15))))
  (fp_text user "literal (at 6 -4 90)" (at 2 -1 30) (layer "F.Fab")
    (effects (font (size 1 1) (thickness 0.15))))
  (fp_line (start 0 -3) (end 4 -3) (stroke (width 0.1) (type solid)) (layer "F.Fab")
    (uuid "11000000-0000-4000-8000-000000000001"))
  (fp_arc (start 4 -3) (mid 5 -2) (end 4 -1) (stroke (width 0.1) (type solid)) (layer "F.Fab"))
  (pad "A1" thru_hole oval (at 6 -4 90) (size 2 3) (drill oval 0.6 1 (offset 0.1 -0.05))
    (layers "*.Cu" "*.Mask") (uuid "11000000-0000-4000-8000-000000000002"))
  (pad "B2" smd rect (at -2 1.5 45) (size 1 2) (layers "F.Cu" "F.Mask" "F.Paste"))
  (pad "" np_thru_hole circle (at -3 -5) (size 1 1) (drill 1) (layers "*.Cu" "*.Mask"))
  (zone (net 0) (net_name "") (layer "F.Cu") (hatch edge 0.5)
    (keepout (tracks not_allowed) (vias allowed) (pads allowed)
      (copperpour not_allowed) (footprints allowed))
    (polygon (pts (xy 0 2) (xy 3 2) (xy 1 4))))
  (model "example.step" (offset (xyz 5 7 -0.5))
    (scale (xyz 2 1 1)) (rotate (xyz 10 0 -90)))
)"#;

fn point(node: &Node, [x, y]: [f64; 2]) -> Result<()> {
    assert!((node.number(1)? - x).abs() < 1e-8, "{node:?}");
    assert!((node.number(2)? - y).abs() < 1e-8, "{node:?}");
    Ok(())
}

// The requested local origin is the centre of A1's slot, (6, -4).
// KiCad can reorder pads and insert default properties during a library save.
fn check_shifted(bytes: &[u8]) -> Result<()> {
    let source = Footprints.import(ROTATED.as_bytes())?;
    let shifted = Footprints.import(bytes)?;
    assert_eq!(shifted.name, source.name);
    assert_eq!(shifted.pads.len(), 3);
    for mut expected in source.pads {
        let pad = shifted
            .pads
            .iter()
            .find(|p| p.number == expected.number)
            .ok_or("Missing pad")?;
        expected.position_mm[0] -= 6.0;
        expected.position_mm[1] += 4.0;
        // Exact identity, angle, drill, local offset, shape and layer set.
        assert_eq!(*pad, expected);
    }
    let mut models = source.models;
    models[0].offset_mm = [-1.0, 3.0, -0.5];
    assert_eq!(shifted.models, models);

    let root = parse(bytes, "footprint")?;
    geometry::geometry(&root)?;
    let a1 = root
        .children("pad")
        .find(|p| p.at(1) == Some("A1"))
        .ok_or("No A1")?;
    assert_eq!(
        a1.value("uuid"),
        Some("11000000-0000-4000-8000-000000000002")
    );
    let reference = root
        .children("property")
        .find(|p| p.at(1) == Some("Reference"))
        .ok_or("Missing reference")?;
    assert_eq!(reference.at(2), Some("U1"));
    point(reference.need("at")?, [-7.0, -1.0])?;
    assert_eq!(reference.need("at")?.at(3), Some("90"));
    let text = root.need("fp_text")?;
    assert_eq!(text.at(2), Some("literal (at 6 -4 90)"));
    point(text.need("at")?, [-4.0, 3.0])?;
    assert_eq!(text.need("at")?.at(3), Some("30"));
    let line = root.need("fp_line")?;
    assert_eq!(
        line.value("uuid"),
        Some("11000000-0000-4000-8000-000000000001")
    );
    point(line.need("start")?, [-6.0, 1.0])?;
    point(line.need("end")?, [-2.0, 1.0])?;
    let arc = root.need("fp_arc")?;
    point(arc.need("start")?, [-2.0, 1.0])?;
    point(arc.need("mid")?, [-1.0, 2.0])?;
    point(arc.need("end")?, [-2.0, 3.0])?;
    let zone = root.need("zone")?;
    assert_eq!(zone.need("keepout")?.value("tracks"), Some("not_allowed"));
    let points = zone
        .need("polygon")?
        .need("pts")?
        .children("xy")
        .collect::<Vec<_>>();
    assert_eq!(points.len(), 3);
    point(points[0], [-6.0, 6.0])?;
    point(points[1], [-3.0, 6.0])?;
    point(points[2], [-5.0, 8.0])
}

#[test]
fn slot_origin_preserves_relative_positions_and_can_be_reversed() -> Result<()> {
    assert_eq!(recenter(ROTATED, 0.0, 0.0)?, ROTATED);
    let shifted = recenter(ROTATED, 6.0, -4.0)?;
    check_shifted(shifted.as_bytes())?;
    let restored = recenter(&shifted, -6.0, 4.0)?;
    assert_eq!(
        Footprints.import(restored.as_bytes())?,
        Footprints.import(ROTATED.as_bytes())?
    );
    Ok(())
}

#[test]
fn local_primitives_trivia_groups_and_unmoved_axis_keep_original_spelling() -> Result<()> {
    let primitives = "(primitives (gr_line (start 2 3) (end 4 5) (width 0.15)))";
    let group = r#"(group "Custom" (uuid "11000000-0000-4000-8000-000000000003")
    (members "11000000-0000-4000-8000-000000000001"))"#;
    let source = format!(
        r#"(footprint "Grouped" (version 20240108) (layer "F.Cu")
  # unmodified (at 2 3)
  (pad "7" smd custom (at 2.000000  3.000000 90) (size 1 1)
    (layers "F.Cu" "F.Mask" "F.Paste") (uuid "11000000-0000-4000-8000-000000000001")
    (options (clearance outline) (anchor rect)) {primitives})
  ; keep spacing (xy 2 3)
  {group}
  (model "Part.step" (scale (xyz 1 2 3)) (rotate (xyz 0 90 0)))
)"#
    )
    .replace('\n', "\r\n");
    let shifted = recenter(&source, 0.0, 0.125)?;
    assert!(shifted.contains("(at 2.000000  "));
    assert!(shifted.contains("\r\n  # unmodified (at 2 3)\r\n"));
    assert!(shifted.contains("\r\n  ; keep spacing (xy 2 3)\r\n"));
    assert!(shifted.contains(primitives));
    assert!(shifted.contains(&group.replace('\n', "\r\n")));
    let loaded = Footprints.import(shifted.as_bytes())?;
    assert_eq!(loaded.pads[0].position_mm, [2.0, 2.875]);
    assert_eq!(loaded.models[0].offset_mm, [0.0, 0.125, 0.0]);
    assert_eq!(loaded.models[0].scale, [1.0, 2.0, 3.0]);
    assert_eq!(loaded.models[0].rotation_deg, [0.0, 90.0, 0.0]);
    Ok(())
}

#[test]
fn unsupported_or_ambiguous_frames_never_give_partial_results() {
    for record in [
        "(at 2 3 90)",
        "(transform (translate 1 2) (rotate 45) (scale 1 1))",
        "(fp_unknown (start 2 4) (end 1 0))",
        "(model part.step (at (xyz 1 2 3)))",
        "(model part.step (offset (xyz 1 2 3)) (offset (xyz 4 5 6)))",
        "(pad A smd rect (at 1 2) (at 3 4) (size 1 1) (layers F.Cu))",
        "(fp_line (start 0 0) (end 3 NaN) (layer F.Fab) (width 0.2))",
        "(zone (layer F.Cu) (polygon (pts (xy 1 2) (xy 4 5) (xy 0 3)))
            (filled_polygon (pts (xy 1 2) (xy 4 5) (xy 0 3))))",
    ] {
        let source = format!("{}  {record})", ROTATED.trim_end_matches(')'));
        assert!(recenter(&source, 1.0, 2.0).is_err(), "{record}");
    }
    for bad in [f64::NAN, f64::INFINITY, f64::MAX, 0.000_000_5] {
        assert!(recenter(ROTATED, bad, 0.0).is_err());
        assert!(recenter(ROTATED, 0.0, bad).is_err());
    }
    // Both the original and the displacement fit, but the result does not.
    let limit = ROTATED.replace("(start 0 -3)", "(start 2147.483647 -3)");
    assert!(recenter(&limit, -0.000_001, 0.0).is_err());
    let off_grid = ROTATED.replace("(start 0 -3)", "(start 0.0000005 -3)");
    assert!(recenter(&off_grid, 1.0, 0.0).is_err());
}

#[test]
fn installed_kicad_rewrites_the_recentered_library() -> Result<()> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let dir = std::env::temp_dir().join(format!("tiara-origin-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let result = (|| -> Result<Vec<u8>> {
        let input = dir.join("Input.pretty");
        let output = dir.join("Saved.pretty");
        fs::create_dir(&input)?;
        fs::write(
            input.join("Rotated.kicad_mod"),
            recenter(ROTATED, 6.0, -4.0)?,
        )?;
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
        Ok(fs::read(output.join("Rotated.kicad_mod"))?)
    })();
    fs::remove_dir_all(&dir)?;
    check_shifted(&result?)
}
