use super::{Layer, Value, write};
use crate::pcb_design::{Edit, Face, NetClass, NetRule, Stack, tests::pair, topola::Topola};

type Test = Result<(), Box<dyn std::error::Error>>;

#[test]
fn private_identifiers_keep_every_rotated_land_and_net_rule() -> Test {
    let mut board = pair();
    let name = "private )(net N1)";
    let mut part = board.parts[0].clone();
    part.at = Some([5., 6.]);
    part.reference = "private reference".into();
    part.rotation = 90;
    let pad = &mut part.pads[0];
    pad.at = [1., 0.];
    pad.size = [3., 4.];
    pad.net = Some(name.into());
    pad.number = "private pad".into();
    let mut second = pad.clone();
    second.at = [-3., 0.];
    second.size = [1., 1.];
    second.shape = "circle".into();
    part.pads.push(second);
    board.parts.push(part);
    board.rules.classes.push(NetClass {
        name: "private power".into(),
        width: 0.6,
    });
    board.rules.nets.push(NetRule {
        net: name.into(),
        class: Some("private power".into()),
        width: None,
    });
    let both = ["A".into(), name.into()];
    let request = Topola::prepare(&board, Layer::Front, &both)?;
    let dsn = str::from_utf8(request.design())?;
    assert!(!dsn.contains("private"));
    assert!(dsn.contains("(place P2 5000 -7000 front 0)"));
    assert!(dsn.contains("(place P3 5000 -3000 front 0)"));
    assert!(dsn.contains("(padstack S2 (shape (circle F.Cu 5000))"));
    assert!(dsn.contains("(net N1 (pins P2-1 P3-1))"));
    assert!(dsn.contains("(rule (width 600) (clearance 202))"));
    assert!(!str::from_utf8(request.commands())?.contains("private"));
    let commands: Value = serde_json::from_slice(request.commands())?;
    let first = &commands["done"][0]["Autoroute"];
    assert_eq!(first[0][0]["pin"], "P2-1");
    assert_eq!(first[0][1]["pin"], "P3-1");
    assert_eq!(first[1]["router"]["routed_band_width"], 600.);
    assert_eq!(
        commands["done"][1]["Autoroute"][1]["router"]["routed_band_width"],
        250.
    );
    board.rules.nets[0].width = Some(0.25);
    let grouped = Topola::prepare(&board, Layer::Front, &both)?;
    let commands: Value = serde_json::from_slice(grouped.commands())?;
    let done = commands["done"].as_array().ok_or("missing history")?;
    assert_eq!(done.len(), 1);
    assert_eq!(
        done[0]["Autoroute"][0]
            .as_array()
            .ok_or("missing pins")?
            .len(),
        4
    );
    let subset = Topola::prepare(&board, Layer::Front, &[name.into()])?;
    assert_eq!(grouped.design(), subset.design());
    let commands: Value = serde_json::from_slice(subset.commands())?;
    assert_eq!(commands["done"][0]["Autoroute"][0], first[0]);
    Ok(())
}

#[test]
fn rear_projection_preserves_net_indices_and_isolates_holes() -> Test {
    let mut board = pair();
    board.rules.layers = 2;
    let mut surface = board.parts[0].clone();
    surface.at = Some([4., 3.]);
    surface.reference = "SURFACE".into();
    surface.pads[0].net = Some("0".into());
    for package in &mut board.parts {
        let pad = &mut package.pads[0];
        pad.kind = "thru_hole".into();
        pad.layers = vec!["*.Cu".into()];
        pad.drill = Some([0.3; 2]);
        pad.shape = "circle".into();
        pad.stack = Some(Stack {
            inner: None,
            back: Face {
                shape: "circle".into(),
                size: [1.5; 2],
                offset: [0.25, 0.],
            },
        });
    }
    let mut hole = board.parts[0].clone();
    hole.reference = "H1".into();
    hole.at = Some([10., 8.]);
    let pad = &mut hole.pads[0];
    pad.net = None;
    pad.number.clear();
    pad.kind = "np_thru_hole".into();
    pad.shape = "oval".into();
    pad.size = [1., 2.];
    pad.drill = Some(pad.size);
    pad.stack = None;
    board.parts.extend([surface, hole]);
    let nets = ["0".to_owned(), "A".to_owned()];
    let (dsn, cmd, obstacles) = write(&board, &nets, Layer::Back, &["A"].into())?;
    let text = str::from_utf8(&dsn)?;
    assert_eq!(obstacles, 1);
    assert!(text.contains("(place P0 2250 -6000 front 0)"));
    assert!(text.contains("(padstack S0 (shape (circle B.Cu 1500))"));
    assert!(text.contains("(padstack S2 (shape (circle B.Cu 2000))"));
    assert!(!text.contains("F.Cu"));
    assert!(!text.contains("(net N0"));
    assert!(text.contains("(net N1 (pins P0-1 P1-1))"));
    assert!(text.contains("(net O0 (pins P2-1))"));
    let commands: Value = serde_json::from_slice(&cmd)?;
    let selected = commands["done"][0]["Autoroute"][0]
        .as_array()
        .ok_or("missing pins")?;
    assert_eq!(selected.len(), 2);
    assert!(selected.iter().all(|pin| pin["layer"] == "B.Cu"));
    let front = Topola::prepare(&board, Layer::Front, &["A".into()])?;
    assert!(str::from_utf8(front.design())?.contains("(net N0 (pins P2-1))"));
    assert!(!str::from_utf8(front.commands())?.contains("P2-1"));
    board.apply(&Edit::Route {
        net: "A".into(),
        points: vec![[2., 6.], [18., 6.]],
    })?;
    assert!(
        Topola::prepare(&board, Layer::Back, &["A".into()])
            .is_err_and(|e| e.contains("No disconnected"))
    );
    Ok(())
}

#[test]
fn isolated_surface_pads_need_a_front_connection_before_rear_routing() -> Test {
    let mut board = pair();
    board.rules.layers = 2;
    let mut surface = board.parts[0].clone();
    surface.at = Some([4., 3.]);
    surface.reference = "S1".into();
    for package in &mut board.parts {
        let pad = &mut package.pads[0];
        pad.kind = "thru_hole".into();
        pad.layers = vec!["*.Cu".into()];
        pad.drill = Some([0.3; 2]);
    }
    board.parts.push(surface);
    assert!(
        Topola::prepare(&board, Layer::Back, &["A".into()])
            .is_err_and(|e| e.contains("No disconnected"))
    );
    board.apply(&Edit::Route {
        net: "A".into(),
        points: vec![[2., 6.], [4., 3.]],
    })?;
    let request = Topola::prepare(&board, Layer::Back, &["A".into()])?;
    let text = str::from_utf8(request.design())?;
    assert!(text.contains("(net N0 (pins P0-1 P1-1))"));
    Ok(())
}

#[test]
fn coincident_and_excess_pads_are_refused_before_routing() {
    let mut board = pair();
    board.parts[0].at = Some([-3., 6.]);
    assert!(
        Topola::prepare(&board, Layer::Front, &["A".into()])
            .is_err_and(|e| e.contains("edge clearance"))
    );
    board.parts[0].at = Some([2., 6.]);
    let duplicate = board.parts[0].pads[0].clone();
    board.parts[0].pads.push(duplicate.clone());
    assert!(
        Topola::prepare(&board, Layer::Front, &["A".into()])
            .is_err_and(|e| e.contains("coincident"))
    );
    board.parts[0].pads = vec![duplicate; 1024];
    assert!(
        Topola::prepare(&board, Layer::Front, &["A".into()]).is_err_and(|e| e.contains("1024"))
    );
}
