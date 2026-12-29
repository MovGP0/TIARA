use super::{Grid, Layer, Layout, Point};
use crate::pcb_design::{EPS, Edit, Face, Land, NetClass, NetRule, Package, Rules, Stack};

fn contact(reference: &str, net: &str, at: Point, plated: bool) -> Package {
    Package {
        reference: reference.into(),
        value: String::new(),
        footprint: "TestPoint".into(),
        fpl: None,
        graphics: Vec::new(),
        at: Some(at),
        rotation: 0,
        pads: vec![Land {
            number: "1".into(),
            at: [0.; 2],
            size: [1.; 2],
            angle: 0.,
            kind: if plated { "thru_hole" } else { "smd" }.into(),
            shape: "circle".into(),
            drill: plated.then_some([0.3; 2]),
            radius: None,
            net: Some(net.into()),
            layers: vec![if plated { "*.Cu" } else { "F.Cu" }.into()],
            stack: None,
        }],
    }
}

fn board() -> Layout {
    Layout {
        width: 20.,
        height: 12.,
        rules: Rules {
            layers: 2,
            clearance: 0.4,
            width: 0.3,
            grid: 0.6,
            classes: vec![NetClass {
                name: "Power".into(),
                width: 0.7,
            }],
            nets: vec![NetRule {
                net: "VCC".into(),
                class: Some("Power".into()),
                width: None,
            }],
        },
        parts: vec![
            contact("P1", "VCC", [2., 6.], true),
            contact("P2", "VCC", [18., 6.], true),
        ],
        tracks: vec![],
        legends: Vec::new(),
    }
}

fn horizontal(layer: Layer) -> Edit {
    Edit::RouteOn {
        net: "VCC".into(),
        points: vec![[2., 6.], [18., 6.]],
        layer,
    }
}

#[test]
fn class_override_changes_swept_radius_and_existing_width_diagnostics() -> Result<(), String> {
    let mut pcb = board();
    pcb.parts.push(contact("S1", "SIG", [10., 7.25], false));
    // Pad edge at 7.25 - 0.5 exactly clears 6 + 0.7/2 + 0.4.
    pcb.apply(&horizontal(Layer::Front))?;
    assert!((pcb.tracks[0].width - 0.7).abs() < EPS);
    assert!(pcb.issues().is_empty());
    pcb.rules.nets[0].width = Some(0.9);
    assert!(
        pcb.issues()
            .iter()
            .any(|issue| issue.contains("0.9 mm net width"))
    );
    pcb.apply(&Edit::ClearTracks)?;
    assert!(pcb.apply(&horizontal(Layer::Front)).is_err());
    assert!(pcb.tracks.is_empty());
    pcb.apply(&Edit::AutoRoute)?;
    assert!((pcb.tracks[0].width - 0.9).abs() < EPS);
    assert!(pcb.tracks[0].points.len() > 2);
    assert!(pcb.issues().is_empty());
    pcb.rules.clearance = 1.5;
    assert!(
        pcb.issues()
            .iter()
            .any(|issue| issue.contains("Clearance below 1.5 mm"))
    );
    Ok(())
}

#[test]
fn opposite_side_crossings_preserve_islands_until_a_plated_hole_joins_them() -> Result<(), String> {
    let mut pcb = board();
    pcb.parts.extend([
        contact("P3", "SIG", [10., 2.], true),
        contact("P4", "SIG", [10., 10.], true),
    ]);
    pcb.apply(&horizontal(Layer::Front))?;
    let vertical = |layer| Edit::RouteOn {
        net: "SIG".into(),
        points: vec![[10., 2.], [10., 10.]],
        layer,
    };
    assert!(pcb.apply(&vertical(Layer::Front)).is_err());
    pcb.apply(&vertical(Layer::Back))?;
    assert!((pcb.tracks[1].width - pcb.rules.width).abs() < EPS);
    assert!(pcb.issues().is_empty(), "{:?}", pcb.issues());
    for package in &mut pcb.parts[2..] {
        package.pads[0].net = Some("VCC".into());
    }
    pcb.tracks[1].net = "VCC".into();
    pcb.tracks[1].width = pcb.rules.width_for("VCC");
    assert!(
        pcb.issues()
            .iter()
            .any(|s| s.contains("2 separate copper islands"))
    );
    pcb.parts.push(contact("P5", "VCC", [10., 6.], true));
    assert!(pcb.issues().is_empty(), "{:?}", pcb.issues());
    Ok(())
}

#[test]
fn auto_uses_back_for_plated_endpoints_but_never_jumps_to_front_smd() -> Result<(), String> {
    let mut pcb = board();
    let mut wall = contact("U1", "SIG", [10., 6.], false);
    wall.pads[0].shape = "rect".into();
    wall.pads[0].size = [1., 11.2];
    pcb.parts.push(wall);
    pcb.rules.layers = 1;
    assert!(pcb.apply(&horizontal(Layer::Back)).is_err());
    pcb.apply(&Edit::AutoRoute)?;
    assert!(pcb.tracks.is_empty());
    pcb.rules.layers = 2;
    pcb.apply(&Edit::AutoRoute)?;
    assert_eq!(pcb.tracks[0].layer, Layer::Back);
    assert!((pcb.tracks[0].width - 0.7).abs() < EPS);
    assert!(pcb.issues().is_empty());
    pcb.parts[1] = contact("S2", "VCC", [18., 6.], false);
    assert!(pcb.issues().iter().any(|s| s.contains("unconnected end")));
    pcb.apply(&Edit::ClearTracks)?;
    pcb.apply(&Edit::AutoRoute)?;
    assert!(pcb.tracks.is_empty());
    Ok(())
}

#[test]
fn automatic_extensions_keep_the_existing_tracks_layer() -> Result<(), String> {
    let mut pcb = board();
    pcb.apply(&Edit::RouteOn {
        net: "VCC".into(),
        points: vec![[2., 6.], [10., 6.]],
        layer: Layer::Back,
    })?;
    // The nearest site is the back track's open end. Front routing from
    // that point would leave the two copper islands electrically separate.
    pcb.apply(&Edit::AutoRoute)?;
    assert_eq!(pcb.tracks.len(), 2);
    assert_eq!(pcb.tracks[1].layer, Layer::Back);
    assert!(pcb.issues().is_empty(), "{:?}", pcb.issues());

    pcb.apply(&Edit::RemoveTrack { index: 1 })?;
    pcb.parts[1] = contact("S2", "VCC", [18., 6.], false);
    pcb.apply(&Edit::AutoRoute)?;
    assert_eq!(pcb.tracks[1].layer, Layer::Front);
    assert_eq!(pcb.tracks[1].points, [[2., 6.], [18., 6.]]);
    assert!(pcb.issues().iter().any(|s| s.contains("unconnected end")));
    Ok(())
}

#[test]
fn rear_obstacles_use_offset_fpl_contours_and_not_the_front_envelope() -> Result<(), String> {
    let mut pcb = board();
    let mut pad = contact("P3", "SIG", [10., 7.5], true);
    pad.pads[0].stack = Some(Stack {
        back: Face {
            shape: "circle".into(),
            size: [1.6; 2],
            offset: [0., -0.2],
        },
        inner: None,
    });
    pcb.parts.push(pad);
    assert!(pcb.apply(&horizontal(Layer::Back)).is_err());
    pcb.apply(&horizontal(Layer::Front))?;
    assert!(pcb.issues().is_empty());
    pcb.tracks[0].layer = Layer::Back;
    assert!(pcb.issues().iter().any(|s| s.contains("Clearance")));
    Ok(())
}

#[test]
fn placement_and_routing_observe_board_spacing_and_grid() -> Result<(), String> {
    let mut pcb = board();
    pcb.rules.clearance = 1.5;
    for package in &mut pcb.parts {
        package.at = None;
    }
    pcb.apply(&Edit::AutoPlace)?;
    // 0.5 mm pad radius, 1.5 mm gap between copper and the board edge.
    assert_eq!(pcb.parts[0].at, Some([2., 2.]));
    assert_eq!(pcb.parts[1].at, Some([4.5, 2.]));
    let grid = Grid::new(&pcb, [2., 2.], [4.5, 2.], pcb.rules.width_for("VCC"));
    assert!((grid.step - 0.6).abs() < EPS);
    assert_eq!(grid.point(grid.first + 1), [2.6, 2.]);
    pcb.rules.width = 3.5;
    pcb.rules.nets.clear();
    assert!(pcb.apply(&horizontal(Layer::Front)).is_err());
    Ok(())
}

#[test]
fn selected_routes_respect_the_face_and_keep_unselected_copper() -> Result<(), String> {
    let mut pcb = board();
    pcb.parts.extend([
        contact("U1", "SIG", [10., 0.9], false),
        contact("U2", "SIG", [10., 11.1], false),
        contact("U3", "CLK", [3., 2.], true),
        contact("U4", "CLK", [5., 2.], true),
    ]);
    let sig = ["SIG".into()];
    let power = ["VCC".into()];
    pcb.route_selected(Layer::Back, &sig)?;
    assert!(pcb.tracks.is_empty());
    pcb.route_selected(Layer::Front, &sig)?;
    assert_eq!(pcb.tracks.len(), 1);
    let original = pcb.clone();
    // The full-height SIG trace prevents a front route. No automatic
    // fallback is permitted when the user explicitly selects a layer.
    pcb.route_selected(Layer::Front, &power)?;
    assert_eq!(pcb, original);
    pcb.route_selected(Layer::Back, &power)?;
    assert_eq!(pcb.tracks.len(), 2);
    assert_eq!(pcb.tracks[0], original.tracks[0]);
    assert_eq!(pcb.tracks[1].layer, Layer::Back);
    assert_eq!(pcb.tracks[1].net, "VCC");
    let routed = pcb.clone();
    pcb.route_selected(Layer::Front, &power)?;
    assert!(pcb.route_selected(Layer::Front, &[]).is_err());
    assert!(
        pcb.route_selected(Layer::Front, &["CLK".into(), "CLK".into()])
            .is_err()
    );
    assert!(pcb.route_selected(Layer::Back, &["absent".into()]).is_err());
    assert_eq!(pcb, routed);
    Ok(())
}

fn bend(at: Point) -> Edit {
    Edit::Reshape {
        index: 0,
        points: vec![[2., 6.], at, [18., 6.]],
    }
}

#[test]
fn bend_edits_retain_identity_and_fail_atomically() -> Result<(), String> {
    let mut pcb = board();
    pcb.parts.push(contact("U1", "SIG", [10., 3.], true));
    pcb.route_selected(Layer::Back, &["VCC".into()])?;
    pcb.rules.nets[0].width = Some(0.3);
    let original = pcb.clone();
    pcb.apply(&bend([10., 7.]))?;
    pcb.apply(&bend([10., 9.]))?;
    let edited = pcb.clone();
    assert_eq!(edited.tracks[0].points[1], [10., 9.]);
    for edit in [
        bend([10., 3.]),
        bend([10., 0.1]),
        bend([2., 6.]),
        bend([f64::NAN, 4.]),
        Edit::Reshape {
            index: 0,
            points: vec![[3., 6.], [18., 6.]],
        },
        Edit::Reshape {
            index: 0,
            points: vec![[2., 6.], [17., 6.]],
        },
        Edit::Reshape {
            index: 1,
            points: vec![],
        },
    ] {
        assert!(pcb.apply(&edit).is_err());
        assert_eq!(pcb, edited);
    }
    pcb.apply(&Edit::Reshape {
        index: 0,
        points: vec![[2., 6.], [18., 6.]],
    })?;
    assert_eq!(pcb, original);
    Ok(())
}

#[test]
fn new_contacts_cannot_mask_a_lost_branch_or_tap() -> Result<(), String> {
    let mut pcb = board();
    pcb.parts.extend([
        contact("P3", "VCC", [10., 10.], true),
        contact("P4", "VCC", [10., 3.], true),
    ]);
    pcb.apply(&horizontal(Layer::Front))?;
    pcb.apply(&Edit::Route {
        net: "VCC".into(),
        points: vec![[10., 10.], [10., 6.]],
    })?;
    let old = pcb.clone();
    // Pulling the bend to P4 would leave exactly as many islands but
    // detach the P3 branch. Pulling it to P3 would leave a dangling stub.
    for at in [[10., 3.], [10., 10.]] {
        assert!(pcb.apply(&bend(at)).is_err_and(|e| e.contains("junction")));
        assert_eq!(pcb, old);
    }
    pcb.tracks.pop();
    pcb.parts[2].at = Some([10., 6.]);
    let old = pcb.clone();
    assert!(
        pcb.apply(&bend([10., 3.]))
            .is_err_and(|e| e.contains("junction"))
    );
    assert_eq!(pcb, old);
    Ok(())
}

#[test]
fn movable_crossing_can_slide_past_an_adjacent_segment() -> Result<(), String> {
    let mut pcb = board();
    pcb.parts.extend([
        contact("P3", "VCC", [10., 10.], true),
        contact("P4", "VCC", [10., 2.], true),
    ]);
    pcb.apply(&horizontal(Layer::Front))?;
    pcb.apply(&Edit::Route {
        net: "VCC".into(),
        points: vec![[10., 10.], [10., 6.], [10., 2.]],
    })?;
    pcb.apply(&bend([10., 8.]))?;
    assert!(pcb.issues().is_empty(), "{:?}", pcb.issues());
    Ok(())
}
