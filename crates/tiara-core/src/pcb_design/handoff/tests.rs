use super::Layout;
use tiara_circuit::pcb::{Board, Component, Net, Pad};
use tiara_parts::{Footprint, Pad as Contact};

fn projection() -> Board {
    Board {
        parts: vec![Component {
            reference: "J1".into(),
            value: "Test".into(),
            footprint: "Bench:Socket".into(),
            pads: vec!["A1".into(), "02".into()],
        }],
        nets: vec![Net {
            name: "D+".into(),
            pads: vec![Pad {
                reference: "J1".into(),
                number: "A1".into(),
            }],
        }],
    }
}

fn socket() -> Footprint {
    let pad = |number: &str, x| Contact {
        number: number.into(),
        kind: "smd".into(),
        shape: "roundrect".into(),
        position_mm: [x, 1.0],
        angle: 30.0,
        size_mm: [2.0, 1.5],
        drill_mm: None,
        offset_mm: [0.0, 0.0],
        corner_radius_mm: Some(0.25),
        has_shape_overrides: false,
        copper_faces: Vec::new(),
        layers: vec!["F.Cu".into(), "F.Paste".into()],
    };
    let hole = Contact {
        kind: "np_thru_hole".into(),
        shape: "circle".into(),
        size_mm: [1.0; 2],
        drill_mm: Some([1.0; 2]),
        layers: vec!["*.Cu".into(), "*.Mask".into()],
        corner_radius_mm: None,
        ..pad("", -6.0)
    };
    Footprint {
        name: "Socket".into(),
        layer: "F.Cu".into(),
        description: String::new(),
        tags: String::new(),
        fields: vec![],
        models: vec![],
        pads: vec![pad("02", -3.0), hole, pad("A1", 0.0), pad("A1", 3.0)],
    }
}

#[test]
fn assigned_lands_match_by_exact_number_including_repeated_copper() -> Result<(), String> {
    let layout = Layout::from_board(&projection(), 40.0, 25.0, |name| {
        assert_eq!(name, "Bench:Socket");
        Ok(socket())
    })?;
    let package = &layout.parts[0];
    assert_eq!(package.at, None);
    assert_eq!(package.pads.len(), 4);
    assert_eq!(package.pads[0].number, "02");
    assert_eq!(package.pads[0].net, None);
    assert_eq!(package.pads[1].number, "");
    assert_eq!(package.pads[1].drill, Some([1.0, 1.0]));
    for pad in &package.pads[2..] {
        assert_eq!(pad.net.as_deref(), Some("D+"));
        assert!((pad.angle + 30.0).abs() < f64::EPSILON);
        assert_eq!(pad.layers, ["F.Cu", "F.Paste"]);
        assert_eq!(pad.radius, Some(0.25));
    }
    assert!(layout.kicad().is_err());
    Ok(())
}

#[test]
fn refuses_missing_or_ambiguous_electrical_contacts() {
    let mut board = projection();
    board.parts[0].pads.push("B".into());
    let error = Layout::from_board(&board, 50.0, 50.0, |_| Ok(socket()));
    assert!(matches!(error,Err(text) if text.contains("J1")&&text.contains("pad B")));
    let mut board = projection();
    board.parts[0].pads.pop();
    let error = Layout::from_board(&board, 50.0, 50.0, |_| Ok(socket()));
    assert!(matches!(error,Err(text) if text.contains("J1")&&text.contains("02")));
    let mut board = projection();
    let mut other = board.nets[0].clone();
    other.name = "Other".into();
    board.nets.push(other);
    assert!(Layout::from_board(&board, 50.0, 50.0, |_| Ok(socket())).is_err());
    board.nets[1].pads[0].number = "2".into();
    assert!(Layout::from_board(&board, 50.0, 50.0, |_| Ok(socket())).is_err());
}

#[test]
fn unsupported_land_details_are_never_silently_discarded() {
    fn rejects(change: impl FnOnce(&mut Footprint)) {
        let mut footprint = socket();
        change(&mut footprint);
        let result = Layout::from_board(&projection(), 50.0, 25.0, |_| Ok(footprint.clone()));
        assert!(matches!(result,Err(error) if error.contains("J1")));
    }
    rejects(|p| p.name = "Other:Socket".into());
    rejects(|p| p.layer = "B.Cu".into());
    rejects(|p| p.pads[0].offset_mm = [0.1, 0.0]);
    rejects(|p| p.pads[0].has_shape_overrides = true);
    rejects(|p| p.pads[0].shape = "custom".into());
    rejects(|p| p.pads[0].layers.push("B.Cu".into()));
    rejects(|p| p.pads[0].corner_radius_mm = None);
    rejects(|p| p.pads[1].number = "02".into());
}
