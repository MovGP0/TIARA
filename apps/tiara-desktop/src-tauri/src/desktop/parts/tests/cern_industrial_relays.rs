use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_wired_styles;
use tiara_parts::drawing::Geometry;

#[test]
fn industrial_changeovers_keep_coils_and_throws_separate_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("industrial.tsm");
    let items = library("Relays")?;
    let cases: &[(&str, &[&str])] = &[
        (
            "FCL_FTR-F1C",
            &["4:COIL1 5:COIL2", "2:C 3:NC 1:NO", "7:C 6:NC 8:NO"],
        ),
        // The supplier view is unlabelled. Keep the existing CERN terminal assignment.
        ("IMO_SRM-1C", &["1:COIL1 2:COIL2", "3:C 5:NC 4:NO"]),
        (
            "PHOENIX_REL-MR",
            &["1:COIL1 8:COIL2", "3:C 2:NC 4:NO", "6:C 7:NC 5:NO"],
        ),
        (
            "RELPOL_RM84-xx12",
            &["A1:A1 A2:A2", "11:C 12:NC 14:NO", "21:C 22:NC 24:NO"],
        ),
        ("NTE_R24-5D10-24", &["1:COIL1 2:COIL2", "4:C 3:NC 5:NO"]),
        (
            "NTE_R25-11D10-24",
            &["1:COIL1 22:COIL2", "9:C 7:NC 11:NO", "14:C 16:NC 12:NO"],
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
                check(&drawing, number, name, "passive")?;
            }
        }
    }
    Ok(())
}

#[test]
fn abb_contactors_distinguish_the_three_main_poles_from_the_auxiliary() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("contactor.tsm");
    let items = library("Relays")?;
    for name in ["REL_ABB_B7-30-10-P-80", "REL_ABB_BC6-30-10-P"] {
        let item = find(&items, name)?;
        for (unit, pair) in (1_u16..).zip([
            [("A1", "A1"), ("A2", "A2")],
            [("1", "L1"), ("2", "T1")],
            [("3", "L2"), ("4", "T2")],
            [("5", "L3"), ("6", "T3")],
            [("13", "NO_AUX"), ("14", "C_AUX")],
        ]) {
            let drawing = verify_wired_styles(item, unit, &saved)?;
            assert_eq!(drawing.pins.len(), 2);
            for (number, role) in pair {
                check(&drawing, number, role, "passive")?;
            }
            // IEC 60617-7 figure 07-13-02 adds a semicircle on the fixed side.
            let qualifiers = drawing
                .artwork
                .graphics
                .iter()
                .filter(|g| matches!(&g.geometry, Geometry::Arc { .. }))
                .count();
            assert_eq!(
                qualifiers,
                usize::from((2..=4).contains(&unit)),
                "{name} unit {unit}"
            );
        }
    }
    Ok(())
}
