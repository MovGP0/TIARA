//! PCB design geometry and editing regressions.
use super::{Edit, Land, Layout, Package, Point, TRACK_WIDTH, Track, geometry::Shape};

fn part(reference: &str, at: Point, net: &str) -> Package {
    Package {
        reference: reference.into(),
        value: "1k".into(),
        footprint: "Fixture:Contact".into(),
        fpl: None,
        graphics: Vec::new(),
        at: Some(at),
        rotation: 0,
        pads: vec![Land {
            number: "1".into(),
            at: [0.0; 2],
            size: [1.0; 2],
            angle: 0.0,
            kind: "smd".into(),
            shape: "rect".into(),
            drill: None,
            radius: None,
            net: Some(net.into()),
            layers: vec!["F.Cu".into()],
            stack: None,
        }],
    }
}

pub(super) fn pair() -> Layout {
    Layout {
        rules: super::Rules::default(),
        width: 20.0,
        height: 12.0,
        parts: vec![part("R1", [2.0, 6.0], "A"), part("R2", [18.0, 6.0], "A")],
        tracks: Vec::new(),
        legends: Vec::new(),
    }
}

fn trace(net: &str, from: Point, to: Point) -> Track {
    Track {
        layer: super::Layer::Front,
        net: net.into(),
        width: TRACK_WIDTH,
        points: vec![from, to],
    }
}

fn issue(layout: &Layout, text: &str) -> bool {
    layout.issues().iter().any(|message| message.contains(text))
}

#[test]
fn edit_contract_and_supported_geometry_round_trip() -> Result<(), String> {
    let mut board = pair();
    let command =
        serde_json::from_str(r#"{"kind":"place","reference":"R2","at":null,"rotation":90}"#)
            .map_err(|why| why.to_string())?;
    board.apply(&command)?;
    assert!(board.parts[1].at.is_none());
    assert!(issue(&board, "not placed"));
    let json = serde_json::to_value(&board).map_err(|why| why.to_string())?;
    assert_eq!(json["parts"][1]["rotation"], 90);
    assert_eq!(
        json["parts"][0]["pads"][0]["drill"],
        serde_json::Value::Null
    );
    let restored: Layout = serde_json::from_value(json).map_err(|why| why.to_string())?;
    assert_eq!(restored, board);
    assert!(matches!(
        serde_json::from_str::<Edit>(r#"{"kind":"autoPlace"}"#),
        Ok(Edit::AutoPlace)
    ));
    assert!(serde_json::from_str::<Edit>(r#"{"kind":"autoPlace","extra":0}"#).is_err());
    board.parts[0].pads[0].layers.push("B.Cu".into());
    assert!(board.validate().is_err());
    board.parts[0].pads[0].layers.pop();
    board.parts[0].pads[0].angle = f64::NAN;
    assert!(board.validate().is_err());
    Ok(())
}

#[test]
fn rotated_rounded_and_capsule_distances_do_not_use_bounding_box_corners() {
    let mut pad = pair().parts[0].pads.remove(0);
    pad.size = [4.0, 2.0];
    pad.at = [2.0, 0.0];
    pad.angle = 90.0;
    pad.shape = "roundrect".into();
    pad.radius = Some(0.5);
    let shape = Shape::land([4.0, 4.0], 90, &pad);
    assert_eq!(shape.at, [4.0, 6.0]);
    let at_corner = Shape::segment([6.0, 7.0], [6.0, 7.0], 0.0);
    assert!((shape.gap(at_corner) - (0.5_f64.sqrt() - 0.5)).abs() < 1e-8);
    assert!(!shape.blocks(at_corner, super::CLEARANCE));
    pad.shape = "oval".into();
    pad.radius = None;
    let oval = Shape::land([4.0, 4.0], 90, &pad);
    assert!((oval.gap(at_corner) - (2.0_f64.sqrt() - 1.0)).abs() < 1e-8);
    let crossing = Shape::segment([0.0, 0.0], [10.0, 10.0], 0.25);
    assert!(crossing.gap(Shape::segment([0.0, 10.0], [10.0, 0.0], 0.25)) < 0.0);
}

#[test]
fn placement_preserves_fixed_parts_and_rolls_back_no_fit() -> Result<(), String> {
    let mut board = pair();
    board.parts[1].at = None;
    board.parts[1].pads[0].at = [-5.0, 1.0];
    board.apply(&Edit::AutoPlace)?;
    assert_eq!(board.parts[0].at, Some([2.0, 6.0]));
    assert!(board.parts[1].at.is_some());
    assert!(!issue(&board, "edge"));
    assert!(!issue(&board, "overlap"));
    board.parts[1].at = None;
    board.parts[1].pads[0].size = [30.0; 2];
    let original = board.clone();
    assert!(board.apply(&Edit::AutoPlace).is_err());
    assert_eq!(board, original);
    Ok(())
}

#[test]
fn manual_tracks_connect_crossings_and_show_open_ends_after_moves() -> Result<(), String> {
    let mut board = pair();
    assert!(issue(&board, "Unrouted net A"));
    board.apply(&Edit::Route {
        net: "A".into(),
        points: vec![[2.0, 6.0], [8.0, 6.0], [18.0, 6.0]],
    })?;
    assert_eq!(board.issues(), Vec::<String>::new());
    board.apply(&Edit::Place {
        reference: "R2".into(),
        at: Some([18.0, 10.0]),
        rotation: 0,
    })?;
    assert!(issue(&board, "unconnected end"));
    assert!(issue(&board, "Unrouted net A"));
    board.apply(&Edit::Route {
        net: "A".into(),
        points: vec![[18.0, 10.0], [18.0, 6.0]],
    })?;
    assert_eq!(board.issues(), Vec::<String>::new());
    board.apply(&Edit::RemoveTrack { index: 1 })?;
    assert!(board.apply(&Edit::RemoveTrack { index: 1 }).is_err());
    board.apply(&Edit::ClearTracks)?;
    assert_eq!(board.tracks, Vec::<Track>::new());
    board.apply(&Edit::Resize {
        width: 10.0,
        height: 7.0,
    })?;
    assert!(issue(&board, "edge"));
    Ok(())
}

#[test]
fn manual_and_auto_routes_respect_existing_copper_and_exact_clearance() -> Result<(), String> {
    let mut board = pair();
    board.parts.push(part("U1", [10.0, 3.0], "B"));
    board.parts.push(part("U2", [10.0, 9.0], "B"));
    let barrier = trace("B", [10.0, 3.0], [10.0, 9.0]);
    board.tracks.push(barrier.clone());
    assert!(
        board
            .apply(&Edit::Route {
                net: "A".into(),
                points: vec![[2.0, 6.0], [18.0, 6.0]]
            })
            .is_err()
    );
    assert_eq!(board.tracks.len(), 1);
    board.apply(&Edit::AutoRoute)?;
    assert_eq!(board.tracks[0], barrier);
    assert_eq!(board.tracks.len(), 2);
    assert!(board.tracks[1].points.len() > 2);
    assert!(board.issues().is_empty(), "{:?}", board.issues());
    let routed = board.clone();
    board.apply(&Edit::AutoRoute)?;
    assert_eq!(board, routed);
    board.tracks[1] = trace("A", [2.0, 6.0], [18.0, 6.0]);
    assert!(issue(&board, "short"));
    Ok(())
}

#[test]
fn duplicate_lands_without_a_net_are_one_contact_and_conflicting_assignments_fail() {
    let mut board = pair();
    let part = &mut board.parts[0];
    part.pads[0].net = None;
    let mut second = part.pads[0].clone();
    second.at = [0.1, 0.0];
    part.pads.push(second);
    assert_eq!(board.issues(), Vec::<String>::new());
    board.parts[0].pads[1].net = Some("A".into());
    assert!(board.validate().is_err());
}

#[test]
fn holes_and_blocked_routes_never_force_a_short() -> Result<(), String> {
    let mut board = pair();
    let mut barrier = part("H1", [10.0, 6.0], "");
    let hole = &mut barrier.pads[0];
    hole.kind = "np_thru_hole".into();
    hole.layers = vec!["*.Cu".into(), "*.Mask".into()];
    hole.shape = "oval".into();
    hole.size = [1.0, 11.6];
    hole.drill = Some(hole.size);
    hole.net = None;
    hole.number.clear();
    board.parts.push(barrier);
    board.apply(&Edit::AutoRoute)?;
    assert_eq!(board.tracks, Vec::<Track>::new());
    assert!(issue(&board, "Unrouted net A"));
    board.parts[2].pads[0].net = Some("A".into());
    assert!(board.validate().is_err());
    Ok(())
}

#[test]
fn pad_clearance_uses_copper_boundaries_and_skips_same_net_trace_contacts() -> Result<(), String> {
    let mut board = pair();
    board.parts.push(part("U1", [10.0, 6.825], "B"));
    board.apply(&Edit::AutoRoute)?;
    assert_eq!(board.tracks[0].points.len(), 2);
    assert_eq!(board.issues(), Vec::<String>::new());
    board.parts[2].at = Some([10.0, 6.824]);
    assert!(issue(&board, "Clearance"));
    board.parts[2].at = Some([2.0, 6.0]);
    assert!(issue(&board, "collision"));
    Ok(())
}
