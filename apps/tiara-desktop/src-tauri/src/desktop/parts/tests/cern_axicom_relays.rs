use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{verify_bonded_styles, verify_wired_styles};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// DIN EN 60617 figure 07-15-15 adds the permanent magnet to the winding.
fn magnets(drawing: &Drawing) -> usize {
    drawing.artwork.graphics.iter().filter(|g|g.fill==Fill::Outline && matches!(&g.geometry,Geometry::Polyline{points} if points.len()==9 && points.first()==points.last())).count()
}

#[test]
fn axicom_monostable_coils_and_blades_keep_their_terminal_roles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("axicom.tsm");
    let items = library("Relays")?;
    // In the coil unit only, NC denotes an unused physical terminal.
    // On changeovers NC is a passive contact closed to C at rest.
    let cases: &[(&str, &[&str])] = &[
        ("TYCO-AXICOM_IMB", &["1:COIL+ 8:COIL-", "3:C 6:NO"]),
        (
            "TYCO_IM Non-latching",
            &["1:COIL+ 8:COIL-", "3:C 2:NC 4:NO", "6:C 7:NC 5:NO"],
        ),
        (
            "TYCO_IME Non-latching",
            &["1:COIL+ 8:COIL-", "4:NO 3:C", "5:NO 6:C"],
        ),
        (
            "TYCO-AXICOM_FP2 Non-latching",
            &[
                "1:COIL+ 10:COIL- 5:NC 6:NC",
                "3:C 2:NC 4:NO",
                "8:C 9:NC 7:NO",
            ],
        ),
        (
            "TYCO-AXICOM_MT2",
            &["1:COIL1 16:COIL2", "4:C 6:NC 8:NO", "13:C 11:NC 9:NO"],
        ),
        (
            "TYCO-AXICOM_P2 Non-latching",
            &["1:COIL+ 12:COIL-", "4:C 3:NC 5:NO", "9:C 10:NC 8:NO"],
        ),
        (
            "TYCO-AXICOM_V23026A1xxxB201",
            &["3:COIL+ 8:COIL- 6:NC", "5:C 1:NC 10:NO"],
        ),
    ];
    for &(suffix, units) in cases {
        let item = find(&items, &format!("REL_{suffix}"))?;
        for (unit, expected) in (1_u16..).zip(units) {
            let drawing = verify_wired_styles(item, unit, &saved)?;
            assert_eq!(
                drawing.pins.len(),
                expected.split_whitespace().count(),
                "{suffix}"
            );
            for role in expected.split_whitespace() {
                let (number, name) = role.split_once(':').ok_or("invalid contact role")?;
                let kind = if unit == 1 && name == "NC" {
                    "no_connect"
                } else {
                    "passive"
                };
                check(&drawing, number, name, kind)?;
            }
            assert_eq!(
                magnets(&drawing),
                usize::from(expected.contains("COIL+")),
                "{suffix} unit {unit}"
            );
            for sign in ["+", "-"] {
                assert_eq!(
                    drawing
                        .artwork
                        .graphics
                        .iter()
                        .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==sign)),
                    expected.contains("COIL+"),
                    "{suffix} unit {unit}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn axicom_rf_ground_plane_excludes_launch_returns_spares_and_screen() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("hf.tsm");
    let items = library("Relays")?;
    for (model, screen) in [("HF3", false), ("HF6", true)] {
        let item = find(&items, &format!("REL_TYCO-AXICOM_{model} 5X"))?;
        // TE identifies three plane sites. External grounding advice for
        // the unused winding sites does not establish an internal bond.
        let drawing = verify_bonded_styles(item, 1, &saved, &[&["10", "17", "2"]])?;
        assert_eq!(drawing.pins.len(), 16 + usize::from(screen));
        for (number, name) in [
            ("1", "COIL+"),
            ("11", "COIL-"),
            ("6", "C"),
            ("20", "NC"),
            ("14", "NO"),
            ("12", "UNUSED (GND)"),
            ("22", "UNUSED (GND)"),
        ] {
            check(&drawing, number, name, "passive")?;
        }
        for number in ["2", "10", "17", "5", "7", "13", "15", "19", "21"] {
            check(&drawing, number, "GND", "passive")?;
        }
        if screen {
            check(&drawing, "SHIELD", "SHIELD", "passive")?;
        }
        assert_eq!(magnets(&drawing), 1);
        let graphics = &drawing.artwork.graphics;
        assert_eq!(
            graphics
                .iter()
                .filter(|g| g.stroke.pattern == "dash")
                .count(),
            1 + usize::from(screen)
        );
        assert_eq!(
            graphics
                .iter()
                .filter(|g| matches!(&g.geometry,Geometry::Text{label} if label.value=="Unused"))
                .count(),
            2
        );
    }
    Ok(())
}
