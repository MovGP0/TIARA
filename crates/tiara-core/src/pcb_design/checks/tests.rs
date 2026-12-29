use super::super::{Layer, Track, tests::pair};
use super::{DrcIssue, DrcKind, DrcTarget, MESSAGE_LIMIT};
use serde_json::json;

fn find(issues: &[DrcIssue], kind: DrcKind) -> Result<&DrcIssue, String> {
    issues
        .iter()
        .find(|issue| issue.kind == kind)
        .ok_or_else(|| format!("Missing {kind:?} in {issues:?}"))
}

#[test]
fn disconnected_islands_and_open_track_ends_are_locatable() -> Result<(), String> {
    let mut board = pair();
    let name = "bus 3:V track 1";
    for part in &mut board.parts {
        part.pads[0].net = Some(name.into());
    }
    board.tracks.push(Track {
        net: name.into(),
        points: vec![[2.0, 6.0], [6.0, 6.0], [6.0, 7.0]],
        width: 0.1,
        layer: Layer::Front,
    });
    let before = board.clone();
    let issues = board.diagnostics();
    assert_eq!(board, before);
    assert_eq!(issues.len(), 3);
    assert_eq!(find(&issues, DrcKind::Unrouted)?.net.as_deref(), Some(name));
    assert_eq!(
        find(&issues, DrcKind::Width)?.targets,
        [DrcTarget::Track {
            track: 0,
            segment: None,
            point: None,
        }]
    );
    let open =
        serde_json::to_value(find(&issues, DrcKind::Dangling)?).map_err(|why| why.to_string())?;
    assert_eq!(open["layer"], "front");
    assert_eq!(open["targets"], json!([{"track":0,"segment":1,"point":2}]));
    assert_eq!(
        board.issues(),
        issues
            .into_iter()
            .map(|issue| issue.message)
            .collect::<Vec<_>>()
    );
    board.tracks[0].points = vec![[2.0, 6.0], [18.0, 6.0]];
    board.tracks[0].width = board.rules.width;
    assert!(board.diagnostics().is_empty());
    Ok(())
}

#[test]
fn collision_targets_preserve_both_packages_and_physical_pad_indices() -> Result<(), String> {
    let mut board = pair();
    let mut duplicate = board.parts[0].pads[0].clone();
    duplicate.at = [4.0, 0.0];
    board.parts[0].pads.push(duplicate);
    board.parts[1].at = Some([6.0, 6.0]);
    board.parts[1].pads[0].net = Some("B".into());
    let issues = board.diagnostics();
    let collision =
        serde_json::to_value(find(&issues, DrcKind::Collision)?).map_err(|why| why.to_string())?;
    assert_eq!(
        collision["targets"],
        json!([{"reference":"R1","pad":1},{"reference":"R2","pad":0}])
    );
    assert_eq!(find(&issues, DrcKind::Placement)?.targets.len(), 2);
    board.parts[1].at = Some([7.1, 6.0]);
    assert_eq!(
        find(&board.diagnostics(), DrcKind::Clearance)?
            .targets
            .len(),
        2
    );
    board.parts[1].at = Some([0.5, 6.0]);
    let edge = serde_json::to_value(find(&board.diagnostics(), DrcKind::Edge)?)
        .map_err(|why| why.to_string())?;
    assert_eq!(edge["targets"], json!([{"reference":"R2","pad":0}]));
    Ok(())
}

#[test]
fn both_free_ends_of_a_back_track_are_reported_on_the_back() -> Result<(), String> {
    let mut board = pair();
    board.rules.layers = 2;
    board.tracks.push(Track {
        net: "A".into(),
        points: vec![[2.0, 6.0], [18.0, 6.0]],
        width: board.rules.width,
        layer: Layer::Back,
    });
    let issues = board.diagnostics();
    let dangling = find(&issues, DrcKind::Dangling)?;
    assert_eq!(dangling.layer, Some(Layer::Back));
    assert_eq!(
        dangling.targets,
        [
            DrcTarget::Track {
                track: 0,
                segment: Some(0),
                point: Some(0)
            },
            DrcTarget::Track {
                track: 0,
                segment: Some(0),
                point: Some(1)
            }
        ]
    );
    Ok(())
}

#[test]
fn partial_or_invalid_checks_never_look_clean() -> Result<(), String> {
    let mut board = pair();
    let mut part = board.parts[0].clone();
    part.at = None;
    board.parts.clear();
    for index in 0..=MESSAGE_LIMIT {
        part.reference = format!("C{index}");
        board.parts.push(part.clone());
    }
    let issues = board.diagnostics();
    assert_eq!(issues.len(), MESSAGE_LIMIT + 1);
    assert!(find(&issues, DrcKind::Incomplete)?.targets.is_empty());
    assert_eq!(
        find(&issues, DrcKind::Placement)?.targets,
        [DrcTarget::Package {
            reference: "C0".into(),
            pad: None
        }]
    );
    board.width = f64::NAN;
    let invalid = board.diagnostics();
    assert_eq!(invalid.len(), 1);
    assert_eq!(invalid[0].kind, DrcKind::Incomplete);
    Ok(())
}
