use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_wired_styles;
use tiara_parts::drawing::Geometry;

#[test]
fn guided_relay_units_identify_the_contact_set_and_keep_poles_isolated() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("guided.tsm");
    let items = library("Relays")?;
    // IEC 61810-3 classifies the entire relay. Even the SR6B is Type A.
    // The NC names on break contacts indicate functional, passive terminals.
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "TYCO_SCHRACK_SR4D",
            "Type A",
            &["12:NC 11:NC", "22:NC 21:NC", "34:NO 33:NO", "44:NO 43:NO"],
        ),
        (
            "TYCO_SCHRACK_SR4M",
            "Type A",
            &["12:NC 11:NC", "24:NO 23:NO", "34:NO 33:NO", "44:NO 43:NO"],
        ),
        (
            "TYCO_SCHRACK_SR6A",
            "Type A",
            &[
                "12:NC 11:NC",
                "22:NC 21:NC",
                "32:NC 31:NC",
                "44:NO 43:NO",
                "54:NO 53:NO",
                "64:NO 63:NO",
            ],
        ),
        (
            "TYCO_SCHRACK_SR6B",
            "Type A",
            &[
                "12:NC 11:NC",
                "22:NC 21:NC",
                "34:NO 33:NO",
                "44:NO 43:NO",
                "54:NO 53:NO",
                "64:NO 63:NO",
            ],
        ),
        (
            "TYCO_SCHRACK_SR6C",
            "Type A",
            &[
                "13:NO 14:NO",
                "22:NC 21:NC",
                "34:NO 33:NO",
                "44:NO 43:NO",
                "54:NO 53:NO",
                "64:NO 63:NO",
            ],
        ),
        (
            "ELESTA_RELEYS_SGR282ZK",
            "Type B",
            &["11:C 12:NC 14:NO", "21:C 22:NC 24:NO"],
        ),
    ];
    for &(suffix, kind, contacts) in cases {
        let item = find(&items, &format!("REL_{suffix}"))?;
        let units = std::iter::once("A1:A1 A2:A2").chain(contacts.iter().copied());
        for (unit, expected) in (1_u16..).zip(units) {
            let drawing = verify_wired_styles(item, unit, &saved)?;
            assert_eq!(
                drawing.pins.len(),
                expected.split_whitespace().count(),
                "{suffix}"
            );
            for role in expected.split_whitespace() {
                let (number, name) = role.split_once(':').ok_or("invalid contact role")?;
                check(&drawing, number, name, "passive")?;
            }
            let graphics = &drawing.artwork.graphics;
            let labels = graphics
                .iter()
                .filter_map(|g| match &g.geometry {
                    Geometry::Text { label } => Some(label.value.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(labels, [kind], "{suffix} unit {unit}");
            assert_eq!(
                graphics
                    .iter()
                    .filter(|g| g.stroke.pattern == "dash")
                    .count(),
                1,
                "{suffix} unit {unit}"
            );
        }
    }
    Ok(())
}
