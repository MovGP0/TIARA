use super::{Layer, Topola};
use crate::pcb_design::{Edit, tests::pair};

type Test = Result<(), Box<dyn std::error::Error>>;

fn session(path: &str) -> Vec<u8> {
    format!(
        "(session ID (routes (resolution um 1)
        (library_out (padstack __Via (shape (circle F.Cu 500)) (shape (circle B.Cu 500))))
        (network_out (net N0 (wire (path F.Cu {path}))))))"
    )
    .into_bytes()
}

#[test]
fn returned_geometry_must_connect_real_pads_and_keep_the_net_width() -> Test {
    let layout = pair();
    let finish =
        |path| Topola::prepare(&layout, Layer::Front, &["A".into()])?.finish(&session(path));
    let routed = finish("250 18000 -6000 2000 -6000")?;
    assert_eq!(routed.parts, layout.parts);
    assert_eq!(routed.rules, layout.rules);
    assert_eq!(routed.tracks[0].net, "A");
    assert!(routed.issues().is_empty());
    assert!(finish("200 18000 -6000 2000 -6000").is_err());
    assert!(finish("250 18000 -6000 5000 -6000").is_err());
    assert!(finish("250 18000 -6000 5000 -1 2000 -6000").is_err());
    assert!(Topola::prepare(&routed, Layer::Front, &["A".into()]).is_err());
    assert!(Topola::prepare(&layout, Layer::Back, &["A".into()]).is_err());
    assert!(Topola::prepare(&layout, Layer::Front, &[]).is_err());
    assert!(Topola::prepare(&layout, Layer::Front, &["absent".into()]).is_err());
    assert!(layout.tracks.is_empty());
    Ok(())
}

#[test]
fn refuses_routes_through_obstacles_and_unplaced_boards() -> Test {
    let mut layout = pair();
    let mut part = layout.parts[0].clone();
    part.reference = "U1".into();
    part.at = Some([10., 6.]);
    part.pads[0].net = None;
    layout.parts.push(part);
    let job = Topola::prepare(&layout, Layer::Front, &["A".into()])?;
    let straight = session("250 18000 -6000 2000 -6000");
    assert!(job.finish(&straight).is_err());
    let job = Topola::prepare(&layout, Layer::Front, &["A".into()])?;
    let routed = job.finish(&session("250 18000 -6000 10000 -8500 2000 -6000"))?;
    assert!(routed.issues().is_empty());
    layout.apply(&Edit::Place {
        reference: "U1".into(),
        at: None,
        rotation: 0,
    })?;
    assert!(Topola::prepare(&layout, Layer::Front, &["A".into()]).is_err());
    Ok(())
}
