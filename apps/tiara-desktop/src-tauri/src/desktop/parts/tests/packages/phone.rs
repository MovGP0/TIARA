use super::super::{Fixture, cern::find, files, wiring::verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// Each pole is followed by its optional break contact. Stacked jacks
// append the unit number to both terminal names.
const JACKS: &[(&str, &str, bool, bool)] = &[
    ("AudioJack2", "S T", false, false),
    ("AudioJack2_Ground", "S T", false, true),
    ("AudioJack2_Ground_Switch", "S* T*", false, true),
    ("AudioJack2_Ground_SwitchT", "S T*", false, true),
    ("AudioJack2_Switch", "S* T*", false, false),
    ("AudioJack2_SwitchT", "S T*", false, false),
    ("NJ2FD-V", "S T", false, false),
    ("NMJ4HCD2", "S* T*", false, false),
    ("NMJ4HFD2", "S* T*", false, false),
    ("NMJ4HFD3", "S* T*", false, false),
    ("NMJ4HHD2", "S* T*", false, false),
    ("NRJ4HF", "S* T*", false, false),
    ("NRJ4HF-1", "S T*", false, true),
    ("NRJ4HH", "S* T*", false, false),
    ("NRJ4HH-1", "S T*", false, true),
    ("AudioJack3", "S R T", false, false),
    ("AudioJack3_Ground", "S R T", false, true),
    ("AudioJack3_Ground_Switch", "S* R* T*", false, true),
    ("AudioJack3_Ground_SwitchTR", "S R* T*", false, true),
    ("AudioJack3_Switch", "S* R* T*", false, false),
    ("AudioJack3_SwitchT", "S R T*", false, false),
    ("AudioJack3_SwitchTR", "S R* T*", false, false),
    ("NJ3FD-V", "S R T", false, false),
    ("NJ5FD-V", "S R* T*", false, false),
    ("NJ6FD-V", "S* R* T*", false, false),
    ("NJ6TB-V", "S* R* T*", false, false),
    ("NMJ6HCD2", "S* R* T*", false, false),
    ("NMJ6HCD3", "S* R* T*", false, false),
    ("NMJ6HFD2", "S* R* T*", false, false),
    ("NMJ6HFD2-AU", "S* R* T*", false, false),
    ("NMJ6HFD3", "S* R* T*", false, false),
    ("NMJ6HFD4", "S* R* T*", false, false),
    ("NMJ6HHD2", "S* R* T*", false, false),
    ("NRJ3HF-1", "S R T", false, true),
    ("NRJ6HF", "S* R* T*", false, false),
    ("NRJ6HF-1", "S R* T*", false, true),
    ("NRJ6HF-1-AU", "S R* T*", false, true),
    ("NRJ6HF-AU", "S* R* T*", false, false),
    ("NRJ6HH", "S* R* T*", false, false),
    ("NRJ6HH-1", "S R* T*", false, true),
    ("NRJ6HH-AU", "S* R* T*", false, false),
    ("NRJ6HM-1", "S* R* T*", false, false),
    ("NRJ6HM-1-AU", "S* R* T*", false, false),
    ("NRJ6HM-1-PRE", "S R* T*", false, false),
    ("AudioJack4", "S R2 R1 T", false, false),
    ("AudioJack4_Ground", "S R2 R1 T", false, true),
    ("AudioJack4_Ground_SwitchTR1", "S R2 R1* T*", false, true),
    ("AudioJack4_SwitchT1", "S R2 R1 T*", false, false),
    ("AudioJack4_SwitchTR1", "S R2 R1* T*", false, false),
    ("AudioJack5", "S R3 R2 R1 T", false, false),
    ("AudioJack5_Ground", "S R3 R2 R1 T", false, true),
    ("AudioPlug2", "S T", false, false),
    ("AudioPlug3", "S R T", false, false),
    ("AudioPlug4", "S R2 R1 T", false, false),
    ("AudioJack2_Dual_Ground_Switch", "S* T*", true, true),
    ("AudioJack2_Dual_Switch", "S* T*", true, false),
    ("AudioJack3_Dual_Ground_Switch", "S* R* T*", true, true),
    ("AudioJack3_Dual_Switch", "S* R* T*", true, false),
    ("NSJ12HC", "S* R* T*", true, true),
    ("NSJ12HF-1", "S* R* T*", true, true),
    ("NSJ12HH-1", "S* R* T*", true, true),
    ("NSJ12HL", "S* R* T*", true, true),
    ("NSJ8HC", "S* T*", true, true),
    ("NSJ8HL", "S* T*", true, true),
];

pub(super) fn check_jack(
    body: &Drawing,
    poles: &str,
    suffix: &str,
    ground: bool,
) -> Result<(), String> {
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    let mut count = usize::from(ground);
    assert_eq!(body.terminal("G").is_some(), ground);
    let mut breaks = Vec::new();
    for token in poles.split_whitespace() {
        let pole = token.trim_end_matches('*');
        assert!(labels.contains(&pole));
        let pin = body
            .terminal(&format!("{pole}{suffix}"))
            .ok_or("lost jack pole")?;
        count += 1;
        if token.ends_with('*') {
            let normal = body
                .terminal(&format!("{pole}N{suffix}"))
                .ok_or("lost normal contact")?;
            count += 1;
            let y = pin.position_nm[1];
            assert_eq!(normal.position_nm[1], y - 2_540_000);
            breaks.push([
                [2_540_000, y - 2_540_000],
                [1_200_000, y - 2_540_000],
                [1_200_000, y + 380_000],
            ]);
        }
    }
    assert_eq!(body.pins.len(), count);
    let drawn: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } if points.len() == 3 => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(drawn.len(), breaks.len());
    for contact in breaks {
        assert!(drawn.contains(&contact.as_slice()));
    }
    Ok(())
}

fn check_plug(body: &Drawing, poles: &str) -> Result<(), String> {
    let mut previous = 0;
    for pole in poles.split_whitespace() {
        let pin = body.terminal(pole).ok_or("lost plug contact")?;
        let width = body
            .artwork
            .graphics
            .iter()
            .find_map(|g| match &g.geometry {
                Geometry::Rectangle { start, end }
                    if g.fill == Fill::Outline && start[1] + end[1] == 2 * pin.position_nm[1] =>
                {
                    Some((start[0] - end[0]).abs())
                }
                _ => None,
            })
            .ok_or("lost plug bar")?;
        assert!(
            width > previous,
            "pole {pole} must extend beyond the preceding pole"
        );
        previous = width;
    }
    assert_eq!(body.pins.len(), poles.split_whitespace().count());
    Ok(())
}

#[test]
fn phone_connectors_keep_wired_poles_and_normal_contacts_in_each_unit() -> Result<(), String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Connector_Audio.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("phone.tsm");
    for &(name, poles, dual, ground) in JACKS {
        let item = find(&items, name)?;
        for unit in 1..=if dual { 2 } else { 1 } {
            let body = verify_wired_styles(item, unit, &path)?;
            assert!(
                body.pins
                    .iter()
                    .all(|p| p.electrical == "passive" && p.shape == "line")
            );
            if name.starts_with("AudioPlug") {
                check_plug(&body, poles)?;
            } else {
                let suffix = if dual {
                    unit.to_string()
                } else {
                    String::new()
                };
                check_jack(&body, poles, &suffix, ground && unit == 1)?;
            }
        }
    }
    Ok(())
}
