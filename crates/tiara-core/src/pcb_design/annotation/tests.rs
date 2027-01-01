use super::super::{FplSource, Layer, Layout, Legend, LegendLayer, NetRule, Track, tests::pair};
use tiara_circuit::pcb::{Board, Component, Net, Pad};
use tiara_parts::{Footprint, Pad as Contact};

fn contacts(name: &str, references: &[&str]) -> Net {
    Net {
        name: name.into(),
        pads: references
            .iter()
            .map(|&reference| Pad {
                reference: reference.into(),
                number: "1".into(),
            })
            .collect(),
    }
}

fn projection() -> Board {
    Board {
        parts: ["R1", "R2", "R3", "R4"]
            .map(|reference| Component {
                reference: reference.into(),
                value: "1k".into(),
                footprint: "Fixture:Contact".into(),
                pads: vec!["1".into()],
            })
            .into(),
        nets: vec![contacts("A", &["R1", "R2"]), contacts("B", &["R3", "R4"])],
    }
}

fn saved() -> Layout {
    let mut layout = pair();
    for (i, reference) in ["R3", "R4"].iter().enumerate() {
        let mut part = layout.parts[i].clone();
        part.reference = (*reference).into();
        part.at = Some([if i == 0 { 2.0 } else { 18.0 }, 9.0]);
        part.pads[0].net = Some("B".into());
        layout.parts.push(part);
    }
    for (net, y, width) in [("A", 6.0, 0.3), ("B", 9.0, 0.4)] {
        layout.tracks.push(Track {
            net: net.into(),
            layer: Layer::Front,
            points: vec![[2.0, y], [18.0, y]],
            width,
        });
        layout.rules.nets.push(NetRule {
            net: net.into(),
            class: None,
            width: Some(width),
        });
    }
    layout
}

fn missing(name: &str) -> Result<Footprint, String> {
    Err(format!("Missing {name}"))
}

fn replacement() -> Footprint {
    Footprint {
        name: "Wide".into(),
        layer: "F.Cu".into(),
        description: String::new(),
        tags: String::new(),
        fields: vec![],
        models: vec![],
        pads: vec![Contact {
            number: "1".into(),
            kind: "smd".into(),
            shape: "rect".into(),
            position_mm: [4., 3.],
            angle: 0.,
            size_mm: [1., 1.],
            drill_mm: None,
            offset_mm: [0.; 2],
            corner_radius_mm: None,
            has_shape_overrides: false,
            copper_faces: vec![],
            layers: vec!["F.Cu".into()],
        }],
    }
}

#[test]
fn unchanged_boards_need_no_library_or_diff() -> Result<(), String> {
    let mut board = projection();
    board.parts.reverse();
    let original = saved();
    let (layout, changes) = original.forward(&board, missing)?;
    assert_eq!(layout, original);
    assert!(changes.is_empty());
    Ok(())
}

#[test]
fn retain_placed_compound_lands_and_artwork_across_value_and_net_edits() -> Result<(), String> {
    let mut original = saved();
    original.legends.push(Legend {
        text: "Rev A".into(),
        at: [5., 3.],
        height: 1.0,
        rotation: 90,
        mirrored: false,
        layer: LegendLayer::FrontSilk,
    });
    let part = &mut original.parts[0];
    part.rotation = 90;
    part.fpl = Some(FplSource {
        library: "Local.fpl".into(),
        record: 1,
        origin: "catalog".into(),
    });
    let mut other = part.pads[0].clone();
    other.at = [0., -0.5];
    part.pads.push(other);
    part.graphics.push(tiara_parts::FootprintGraphic {
        layer: "F.Fab".into(),
        drawing: tiara_parts::FootprintDrawing {
            kind: tiara_parts::DrawingKind::Line,
            points: vec![[0., 0.], [1., 1.]],
            arcs: vec![],
            width: 0.1,
            fill: false,
            dash: "solid".into(),
        },
    });
    let mut board = projection();
    board.parts[0].value = "47k".into();
    board.nets[0].name = "B".into();
    board.nets[1].name = "A".into();
    let (layout, changes) = original.forward(&board, missing)?;
    assert_eq!(changes.values.len(), 1);
    assert_eq!(changes.values[0].before, "1k");
    assert_eq!(changes.values[0].after, "47k");
    assert_eq!(changes.renamed_nets.len(), 2);
    assert_eq!(changes.pads.len(), 4);
    assert!(changes.removed_tracks.is_empty());
    assert!(changes.footprints.is_empty());
    assert!(changes.removed_rules.is_empty());
    let mut expected = original.clone();
    expected.parts[0].value = "47k".into();
    for (i, target) in ["B", "A"].iter().enumerate() {
        for part in &mut expected.parts[2 * i..2 * i + 2] {
            for pad in &mut part.pads {
                pad.net = Some((*target).into());
            }
        }
        expected.tracks[i].net = (*target).into();
        expected.rules.nets[i].net = (*target).into();
    }
    assert_eq!(layout, expected);
    assert!(layout.issues().is_empty());
    assert_eq!(layout.forward(&board, missing)?.0, layout);
    Ok(())
}

#[test]
fn splitting_one_net_drops_only_its_copper_and_reports_each_old_index() -> Result<(), String> {
    let mut original = saved();
    original.tracks[0].points[1] = [9., 6.];
    let mut second = original.tracks[0].clone();
    second.points = vec![[9., 6.], [18., 6.]];
    original.tracks.push(second);
    let mut board = projection();
    board.nets[0] = contacts("A", &["R1"]);
    board.nets[1].pads.push(Pad {
        reference: "R2".into(),
        number: "1".into(),
    });
    let (layout, changes) = original.forward(&board, missing)?;
    assert_eq!(changes.removed_tracks, [0, 2]);
    assert_eq!(changes.pads.len(), 1);
    assert_eq!(changes.pads[0].reference, "R2");
    assert_eq!(changes.pads[0].before.as_deref(), Some("A"));
    assert_eq!(changes.pads[0].after.as_deref(), Some("B"));
    assert_eq!(layout.tracks, [original.tracks[1].clone()]);
    assert_eq!(layout.rules, original.rules);
    assert!(
        layout
            .issues()
            .iter()
            .any(|issue| issue.contains("Unrouted net B"))
    );
    assert!(!layout.issues().iter().any(|issue| issue.contains("short")));
    Ok(())
}

#[test]
fn removed_pads_and_recycled_net_labels_do_not_inherit_other_copper() -> Result<(), String> {
    let original = saved();
    let mut board = projection();
    board.parts.truncate(2);
    board.nets = vec![contacts("B", &["R1", "R2"])];
    let (layout, changes) = original.forward(&board, missing)?;
    assert_eq!(changes.removed, ["R3", "R4"]);
    assert_eq!(changes.removed_tracks, [1]);
    assert_eq!(changes.removed_rules, ["B"]);
    assert_eq!(changes.renamed_nets.len(), 1);
    assert_eq!(changes.renamed_nets[0].after, "B");
    assert_eq!(layout.rules.nets.len(), 1);
    assert_eq!(layout.rules.nets[0].width, original.rules.nets[0].width);
    assert_eq!(layout.tracks[0].points, original.tracks[0].points);
    assert_eq!(layout.tracks[0].net, "B");
    assert!(layout.issues().is_empty());
    Ok(())
}

#[test]
fn added_parts_wait_for_placement_and_keep_existing_copper() -> Result<(), String> {
    let original = saved();
    let mut board = projection();
    board.parts.push(Component {
        reference: "C1".into(),
        value: "1u".into(),
        footprint: "Fixture:Wide".into(),
        pads: vec!["1".into()],
    });
    board.nets[0].pads.push(Pad {
        reference: "C1".into(),
        number: "1".into(),
    });
    let (layout, changes) = original.forward(&board, |name| {
        assert_eq!(name, "Fixture:Wide");
        Ok(replacement())
    })?;
    assert_eq!(changes.added, ["C1"]);
    assert_eq!(layout.parts[4].at, None);
    assert_eq!(layout.parts[4].pads[0].net.as_deref(), Some("A"));
    assert_eq!(layout.tracks, original.tracks);
    assert_eq!(layout.parts[..4], original.parts);
    Ok(())
}

#[test]
fn check_the_entire_swept_track_against_rotated_replacement_lands() -> Result<(), String> {
    let mut original = saved();
    original.parts[0].rotation = 90;
    original.rules.layers = 2;
    let mut back = original.tracks[1].clone();
    back.layer = Layer::Back;
    original.tracks.push(back.clone());
    let mut board = projection();
    board.parts[0].footprint = "Fixture:Wide".into();
    let (layout, changes) = original.forward(&board, |_| {
        let mut wide = replacement();
        // After the quarter turn this pad is on the middle of track B.
        wide.pads[0].position_mm = [3., -4.];
        Ok(wide)
    })?;
    assert_eq!(changes.footprints.len(), 1);
    assert_eq!(changes.footprints[0].before, "Fixture:Contact");
    assert_eq!(changes.footprints[0].after, "Fixture:Wide");
    assert_eq!(changes.removed_tracks, [0, 1]);
    assert_eq!(layout.parts[0].at, Some([2., 6.]));
    assert_eq!(layout.parts[0].rotation, 90);
    assert_eq!(layout.tracks, [back]);
    assert!(!layout.issues().iter().any(|issue| issue.contains("short")));
    Ok(())
}

#[test]
fn a_replacement_rear_contour_can_block_only_the_back_trace() -> Result<(), String> {
    let mut original = saved();
    original.rules.layers = 2;
    let mut back = original.tracks[1].clone();
    back.layer = Layer::Back;
    original.tracks.push(back);
    let mut board = projection();
    board.parts[0].footprint = "Fixture:Wide".into();
    let (layout, changes) = original.forward(&board, |_| {
        let mut wide = replacement();
        let pad = &mut wide.pads[0];
        pad.kind = "thru_hole".into();
        pad.drill_mm = Some([0.3; 2]);
        pad.position_mm = [4., 1.3];
        pad.layers = vec!["*.Cu".into()];
        pad.has_shape_overrides = true;
        // Front copper stops at y=7.8. The wider, offset back contour reaches
        // y=9.3, extending through the trace centered at y=9.
        let face = |layer: &str, width, offset| tiara_parts::CopperFace {
            layer: layer.into(),
            shape: "rect".into(),
            corner_radius_mm: None,
            size_mm: [width; 2],
            offset_mm: [0., offset],
        };
        pad.copper_faces = vec![face("F.Cu", 1., 0.), face("B.Cu", 3., 0.5)];
        Ok(wide)
    })?;
    assert_eq!(changes.removed_tracks, [0, 2]);
    assert_eq!(layout.tracks, [original.tracks[1].clone()]);
    Ok(())
}

#[test]
fn new_pad_sets_require_new_geometry_and_keep_proven_landings() -> Result<(), String> {
    let original = saved();
    let mut board = projection();
    board.parts[0].pads.push("02".into());
    assert!(original.forward(&board, missing).is_err());
    let (layout, changes) = original.forward(&board, |_| {
        let mut updated = replacement();
        updated.name = "Contact".into();
        let mut extra = updated.pads[0].clone();
        extra.position_mm = [1.5, 2.];
        extra.number = "02".into();
        updated.pads[0].position_mm = [0.; 2];
        updated.pads.push(extra);
        Ok(updated)
    })?;
    assert_eq!(changes.footprints[0].reference, "R1");
    assert_eq!(layout.parts[0].pads[1].net, None);
    assert_eq!(layout.parts[0].pads[1].number, "02");
    assert_eq!(layout.tracks, original.tracks);
    Ok(())
}

#[test]
fn bad_or_ambiguous_mappings_leave_the_original_untouched() {
    let original = saved();
    let mut board = projection();
    board.parts[0].footprint = "Fixture:Wide".into();
    assert!(original.forward(&board, missing).is_err());
    assert!(
        original
            .forward(&board, |_| {
                let mut incorrect = replacement();
                incorrect.pads[0].number = "01".into();
                Ok(incorrect)
            })
            .is_err()
    );
    let mut board = projection();
    let duplicate = board.nets[1].pads[0].clone();
    board.nets[0].pads.push(duplicate);
    assert!(original.forward(&board, missing).is_err());
    let mut board = projection();
    board.parts[0].reference = "r1".into();
    board.nets[0].pads[0].reference = "r1".into();
    assert!(original.forward(&board, missing).is_err());
    board.parts.push(Component {
        reference: "R1".into(),
        ..board.parts[0].clone()
    });
    assert!(original.forward(&board, missing).is_err());
    let mut board = projection();
    board.nets.clear();
    for part in &mut board.parts {
        part.reference.push('X');
    }
    assert!(original.forward(&board, |_| Ok(replacement())).is_err());
    assert_eq!(original, saved());
}
