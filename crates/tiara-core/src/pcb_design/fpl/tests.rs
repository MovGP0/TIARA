use super::{CopperFace, Footprint, FplSource, Pad, fpl_footprint};
use crate::pcb_design::{Edit, Layout};
use std::fs;
use std::process::Command;
use tiara_circuit::pcb::{Board, Component, Net, Pad as Contact};

// Nominal 58 mil outer, 78 mil inner, 37 mil plated bore.
fn terminal() -> Pad {
    let circle = |layer: &str, diameter| CopperFace {
        layer: layer.to_owned(),
        shape: "circle".into(),
        size_mm: [diameter; 2],
        offset_mm: [0.; 2],
        corner_radius_mm: None,
    };
    Pad {
        number: "1".into(),
        kind: "thru_hole".into(),
        shape: "circle".into(),
        position_mm: [0.; 2],
        size_mm: [1.4732; 2],
        drill_mm: Some([0.9398; 2]),
        angle: 0.,
        offset_mm: [0.; 2],
        corner_radius_mm: None,
        has_shape_overrides: true,
        copper_faces: vec![
            circle("B.Cu", 1.4732),
            circle("In1.Cu", 1.9812),
            circle("F.Cu", 1.4732),
        ],
        layers: ["F.Cu", "B.Cu", "In1.Cu", "B.Mask", "F.Mask"]
            .map(String::from)
            .to_vec(),
    }
}

fn model(pads: Vec<Pad>) -> Footprint {
    Footprint {
        name: "Axial".into(),
        description: String::new(),
        tags: String::new(),
        layer: String::new(),
        fields: vec![],
        models: vec![],
        pads,
    }
}

fn layout(pads: Vec<Pad>) -> Result<Layout, String> {
    let board = Board {
        parts: vec![Component {
            reference: "R1".into(),
            value: "100".into(),
            footprint: "Test:Axial".into(),
            pads: pads.iter().map(|p| p.number.clone()).collect(),
        }],
        nets: vec![Net {
            name: "OUT".into(),
            pads: vec![Contact {
                reference: "R1".into(),
                number: "1".into(),
            }],
        }],
    };
    let footprint = fpl_footprint(model(pads))?;
    let mut result = Layout::from_board(&board, 40., 40., |_| Ok(footprint.clone()))?;
    result.parts[0].fpl = Some(FplSource {
        library: "Test.FPL".into(),
        record: 0,
        origin: "catalog".into(),
    });
    result.apply(&Edit::Place {
        reference: "R1".into(),
        at: Some([10., 20.]),
        rotation: 90,
    })?;
    Ok(result)
}

#[test]
fn shared_hole_preserves_every_face_net_and_library_record() -> Result<(), String> {
    let mut second = terminal();
    second.number = "2".into();
    second.position_mm = [10.16, 0.];
    let design = layout(vec![terminal(), second])?;
    assert!(design.issues().is_empty());
    let json = serde_json::to_vec(&design).map_err(|why| why.to_string())?;
    let reopened: Layout = serde_json::from_slice(&json).map_err(|why| why.to_string())?;
    reopened.validate()?;
    assert_eq!(design, reopened);
    let lands = &reopened.parts[0].pads;
    assert_eq!(lands.len(), 2);
    assert_eq!(lands[0].layers, ["*.Cu", "B.Mask", "F.Mask"]);
    assert_eq!(lands[0].net.as_deref(), Some("OUT"));
    assert_eq!(lands[1].net, None);
    let text = String::from_utf8(reopened.kicad()?).map_err(|why| why.to_string())?;
    assert!(text.contains("(version 20260206)"));
    assert!(text.contains("(size 1.473200 1.473200) (drill 0.939800)"));
    assert!(text.contains("(layer \"Inner\" (shape circle) (size 1.981200 1.981200)"));
    assert_eq!(text.matches("(padstack ").count(), 2);
    assert_eq!(text.matches("(net 1 \"OUT\")").count(), 2);
    Ok(())
}

#[test]
fn uniform_holes_and_front_smd_stay_simple() -> Result<(), String> {
    let mut uniform = terminal();
    uniform.has_shape_overrides = false;
    uniform.copper_faces.clear();
    uniform.layers.remove(2);
    let mut surface = uniform.clone();
    surface.number = "02".into();
    surface.position_mm = [4., 0.];
    surface.kind = "smd".into();
    surface.shape = "rect".into();
    surface.drill_mm = None;
    surface.layers = ["F.Cu", "F.Mask", "F.Paste"].map(String::from).to_vec();
    let design = layout(vec![uniform, surface])?;
    assert!(design.issues().is_empty());
    let text = String::from_utf8(design.kicad()?).map_err(|why| why.to_string())?;
    assert!(text.contains("(pad \"02\" smd rect"));
    assert!(text.contains("(layers \"F.Cu\" \"F.Mask\" \"F.Paste\")"));
    assert!(!text.contains("padstack"));
    Ok(())
}

#[test]
fn inner_clearances_are_checked_independently_of_front_tracks() -> Result<(), String> {
    let mut second = terminal();
    second.number = "2".into();
    second.position_mm = [2.1, 0.];
    let mut design = layout(vec![terminal(), second])?;
    assert!(
        design
            .issues()
            .iter()
            .any(|issue| issue.contains("Clearance"))
    );
    // 1.1 mm from the second centre clears front 58 mil copper plus
    // 0.125 mm trace radius and 0.2 mm gap but not a 78 mil inner ring.
    design.apply(&Edit::Route {
        net: "OUT".into(),
        points: vec![[10., 20.], [10., 21.]],
    })?;
    design.parts[0].at = Some([0.98, 20.]);
    assert!(
        design
            .issues()
            .iter()
            .any(|issue| issue.contains("edge clearance"))
    );
    Ok(())
}

#[test]
fn plated_connection_on_a_rear_face_joins_the_same_island() -> Result<(), String> {
    let mut pad = terminal();
    pad.copper_faces[0].size_mm = [2.4; 2];
    pad.copper_faces[0].offset_mm = [0.25, 0.];
    let mut second = terminal();
    second.number = "2".into();
    second.position_mm = [2.1, 0.];
    let mut design = layout(vec![pad, second])?;
    assert!(design.issues().iter().any(|issue| issue.contains("short")));
    design.parts[0].pads[1].net = Some("OUT".into());
    assert!(design.issues().is_empty());
    design.apply(&Edit::AutoRoute)?;
    assert!(design.tracks.is_empty());
    Ok(())
}

#[test]
fn unresolved_and_inconsistent_geometry_and_forged_records_fail() -> Result<(), String> {
    for case in 0..10 {
        let mut pad = terminal();
        match case {
            0 => pad.copper_faces[0].shape = "custom".into(),
            1 => pad.layers.push("In1.Cu".into()),
            2 => pad.copper_faces[1].offset_mm = [0.6, 0.],
            3 => pad.copper_faces[0].size_mm = [0.9398; 2],
            4 => pad.offset_mm = [0.01, 0.],
            5 => pad.drill_mm = Some([0.6, 0.8]),
            6 => pad.copper_faces[2].size_mm = [2.; 2],
            7 => pad.layers.retain(|layer| layer != "B.Cu"),
            8 => pad.copper_faces.push(pad.copper_faces[1].clone()),
            _ => pad.layers.retain(|layer| layer != "In1.Cu"),
        }
        assert!(fpl_footprint(model(vec![pad])).is_err(), "case {case}");
    }
    for case in 0..4 {
        let mut design = layout(vec![terminal()])?;
        let source = design.parts[0].fpl.as_mut().ok_or("missing source")?;
        match case {
            0 => source.origin = "unknown".into(),
            1 => source.library = "../Name.fpl".into(),
            2 => source.record = 1_000_000,
            _ => source.library = "Name.lib".into(),
        }
        assert!(design.validate().is_err());
    }
    let mut design = layout(vec![terminal()])?;
    let stack = design.parts[0].pads[0]
        .stack
        .as_mut()
        .ok_or("missing pad stack")?;
    stack.back.offset = [0., 0.4];
    assert!(design.validate().is_err());
    Ok(())
}

#[test]
fn installed_kicad_plots_rotated_faces_and_retains_one_bore() -> Result<(), String> {
    let Some(cli) = std::env::var_os("TIARA_TEST_KICAD_CLI") else {
        return Ok(());
    };
    let mut pad = terminal();
    pad.copper_faces[0].shape = "rect".into();
    pad.copper_faces[0].size_mm = [2., 3.];
    pad.copper_faces[0].offset_mm = [0.25, 0.5];
    pad.copper_faces[1].offset_mm = [0.05, 0.125];
    let dir = std::env::temp_dir().join(format!("tiara-fpl-stack-{}", std::process::id()));
    fs::create_dir(&dir).map_err(|why| why.to_string())?;
    let export = || -> Result<_, String> {
        fs::write(dir.join("test.kicad_pcb"), layout(vec![pad])?.kicad()?)
            .map_err(|why| why.to_string())?;
        let run = |args: &[&str]| -> Result<(), String> {
            let output = Command::new(&cli)
                .current_dir(&dir)
                .args(["pcb", "export"])
                .args(args)
                .arg("test.kicad_pcb")
                .output()
                .map_err(|why| why.to_string())?;
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).into_owned());
            }
            Ok(())
        };
        run(&[
            "gerbers",
            "-l",
            "F.Cu,In1.Cu,In2.Cu,B.Cu",
            "--no-protel-ext",
            "--precision",
            "6",
        ])?;
        run(&["ipcd356", "-o", "pads.ipc"])?;
        [
            "test-F_Cu.gbr",
            "test-In1_Cu.gbr",
            "test-In2_Cu.gbr",
            "test-B_Cu.gbr",
            "pads.ipc",
        ]
        .map(|name| fs::read_to_string(dir.join(name)).map_err(|why| why.to_string()))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
    };
    let files = export();
    fs::remove_dir_all(&dir).map_err(|why| why.to_string())?;
    let files = files?;
    assert!(files[0].contains("C,1.473200") && files[0].contains("X10000000Y-20000000D03"));
    for inner in &files[1..3] {
        assert!(inner.contains("C,1.981200") && inner.contains("X9875000Y-20050000D03"));
    }
    assert!(files[3].contains("R,3.000000X2.000000") && files[3].contains("X9500000Y-20250000D03"));
    assert_eq!(files[4].matches("317OUT").count(), 1);
    assert!(files[4].contains("D0370PA00X+003937Y-007874"));
    Ok(())
}
