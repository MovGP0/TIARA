use super::{Land, Layout, Legend, LegendLayer, Package};
use crate::pcb_design::Track;
use std::fs;
use std::process::Command;
use tiara_parts::{FootprintDrawing, FootprintGraphic};

fn sample() -> Layout {
    let through = Land {
        number: "1".into(),
        at: [1.0, 2.0],
        size: [3.0, 2.0],
        angle: 30.0,
        kind: "thru_hole".into(),
        shape: "oval".into(),
        drill: Some([1.6, 0.8]),
        radius: None,
        layers: vec!["*.Cu".into(), "*.Mask".into()],
        stack: None,
        net: Some("OUT".into()),
    };
    let surface = Land {
        number: "2".into(),
        at: [2.0, -5.0],
        size: [2.0, 1.0],
        angle: -30.0,
        kind: "smd".into(),
        shape: "roundrect".into(),
        drill: None,
        radius: Some(0.2),
        layers: vec!["F.Cu".into(), "F.Paste".into(), "F.Mask".into()],
        stack: None,
        net: Some("OUT".into()),
    };
    let hole = Land {
        number: String::new(),
        kind: "np_thru_hole".into(),
        net: None,
        at: [3.0, -8.0],
        size: [1.0; 2],
        angle: 0.0,
        shape: "circle".into(),
        drill: Some([1.0; 2]),
        ..through.clone()
    };
    Layout {
        legends: vec![Legend {
            text: "REV A".into(),
            at: [35.0, 10.0],
            layer: LegendLayer::BackSilk,
            height: 1.0,
            rotation: 30,
            mirrored: true,
        }],
        rules: crate::pcb_design::Rules::default(),
        width: 50.0,
        height: 40.0,
        parts: vec![Package {
            reference: "U1".into(),
            value: "10 k".into(),
            footprint: "Bench:Socket".into(),
            fpl: None,
            graphics: vec![FootprintGraphic {
                layer: "F.Fab".into(),
                drawing: FootprintDrawing {
                    kind: tiara_parts::DrawingKind::Poly,
                    points: vec![[-4., 0.], [-3., 0.], [-2., 1.], [-3., 2.], [-4., 2.]],
                    arcs: vec![1],
                    width: 0.1,
                    fill: true,
                    dash: "solid".into(),
                },
            }],
            at: Some([10.0, 20.0]),
            rotation: 90,
            pads: vec![through, surface, hole],
        }],
        tracks: vec![Track {
            layer: crate::pcb_design::Layer::Front,
            net: "OUT".into(),
            width: 0.25,
            points: vec![[8.0, 21.0], [14.0, 21.0], [15.0, 22.0]],
        }],
    }
}

#[test]
fn four_layer_layout_preserves_back_track_width_and_net() -> Result<(), String> {
    let mut layout = sample();
    layout.rules.layers = 4;
    layout.tracks[0].layer = crate::pcb_design::Layer::Back;
    layout.tracks[0].width = 0.635;
    let text = String::from_utf8(layout.kicad()?).map_err(|why| why.to_string())?;
    assert!(text.contains(r#"(1 "In1.Cu" signal) (2 "In2.Cu" signal)"#));
    assert_eq!(
        text.matches(r#"(width 0.635000) (layer "B.Cu") (net 1)"#)
            .count(),
        2
    );
    layout.rules.layers = 2;
    assert!(!String::from_utf8_lossy(&layout.kicad()?).contains("In1.Cu"));
    layout.rules.layers = 1;
    assert!(layout.kicad().is_err());
    Ok(())
}

#[test]
fn uses_local_centres_absolute_pad_angles_and_exact_net_bindings() -> Result<(), String> {
    let layout = sample();
    let text = String::from_utf8(layout.kicad()?).map_err(|why| why.to_string())?;
    assert!(text.contains("(at 10.000000 20.000000 -90)"));
    assert!(text.contains("(at 1.000000 2.000000 -120)"));
    assert!(text.contains("(at 2.000000 -5.000000 -60)"));
    assert!(text.contains("(drill oval 1.600000 0.800000)"));
    assert!(text.contains("(roundrect_rratio 0.2)"));
    assert!(text.contains("(layers \"F.Cu\" \"F.Paste\" \"F.Mask\")"));
    assert_eq!(text.matches("(net 1 \"OUT\")").count(), 3);
    assert_eq!(text.matches("(segment ").count(), 2);
    assert_eq!(text.matches("(net 1)").count(), 2);
    assert!(text.contains("(layer \"Edge.Cuts\")"));
    assert!(!text.contains("(model "));
    Ok(())
}

#[test]
fn leaves_unrouted_nets_editable_and_quotes_user_fields() -> Result<(), String> {
    let mut layout = sample();
    layout.tracks.clear();
    layout.parts[0].value = "5\" \\ (switch) Ω".into();
    for pad in &mut layout.parts[0].pads[..2] {
        pad.net = Some("out\"a".into());
    }
    let text = String::from_utf8(layout.kicad()?).map_err(|why| why.to_string())?;
    assert!(!text.contains("(segment "));
    assert_eq!(text.matches("(net 1 \"out\\\"a\")").count(), 3);
    assert!(text.contains(r#""Value" "5\" \\ (switch) Ω""#));
    Ok(())
}

#[test]
fn malformed_or_collapsed_features_prevent_export() {
    let mut layout = sample();
    layout.tracks[0].points[1] = [8.000_000_2, 21.0];
    assert!(layout.kicad().is_err());
    let mut layout = sample();
    layout.parts[0].pads[1].size[0] = f64::NAN;
    assert!(layout.kicad().is_err());
    let mut layout = sample();
    layout.parts[0].pads[0].layers.push("B.Cu".into());
    assert!(layout.kicad().is_err());
    let mut layout = sample();
    layout.tracks[0].net = "MISSING".into();
    assert!(layout.kicad().is_err());
}

// The CLI independently reports actual copper locations, drilling, net names
// and rotations. Run this only when an installation is explicitly provided.
#[test]
fn installed_kicad_reads_rotated_lands_and_connected_tracks() -> Result<(), String> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let dir = std::env::temp_dir().join(format!("tiara-kicad-test-{}", std::process::id()));
    fs::create_dir(&dir).map_err(|why| why.to_string())?;
    let result = (|| {
        let run = |args: &[&str]| -> Result<(), String> {
            let output = Command::new(&cli)
                .current_dir(&dir)
                .args(args)
                .arg("sample.kicad_pcb")
                .output()
                .map_err(|why| why.to_string())?;
            if !output.status.success() {
                return Err(format!(
                    "KiCad {args:?}: {} {}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            Ok(())
        };
        fs::write(dir.join("sample.kicad_pcb"), sample().kicad()?)
            .map_err(|why| why.to_string())?;
        run(&[
            "pcb",
            "drc",
            "--severity-error",
            "--exit-code-violations",
            "-o",
            "report.txt",
        ])?;
        run(&["pcb", "export", "ipcd356", "-o", "pads.d356"])?;
        fs::read_to_string(dir.join("pads.d356")).map_err(|why| why.to_string())
    })();
    fs::remove_dir_all(&dir).map_err(|why| why.to_string())?;
    let output = result?;
    // IPC-D-356 uses 0.1 mils with Y inverted. Local (1,2) becomes
    // (8,21) mm after the 90° turn about (10,20). (2,-5) becomes (15,22).
    for (record, location, angle) in [
        ("317OUT", "X+003150Y-008268", "R120"),
        ("327OUT", "X+005906Y-008661", "R060"),
        ("367N/C", "X+007087Y-009055", "R090"),
    ] {
        assert!(
            output.lines().any(|line| line.starts_with(record)
                && line.contains("U1")
                && line.contains(location)
                && line.contains(angle)),
            "{output}"
        );
    }
    Ok(())
}
