use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_bonded_styles;

#[test]
fn reed_windings_contacts_and_unused_sites_survive_wiring_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("reed.tsm");
    let items = library("Relays")?;
    // The primed numbers are separate physical terminals on the second winding.
    let cases: &[(&str, &[&str])] = &[
        ("BRIGHT_TOWARD_SIW-1A", &["3:COIL+ 5:COIL-", "1:C 7:NO"]),
        (
            "CELDUC_D31Ax100",
            &["2:COIL+ 6:COIL-", "1:C 14:C 7:NO 8:NO 9:NC 13:NC"],
        ),
        ("CYNERGY3_DAT7xxxx", &["3:COIL1 4:COIL2", "1:C 2:NO"]),
        ("CYNERGY3_DBT7xxxx", &["4:COIL+ 3:COIL-", "1:C 2:NC"]),
        ("GUENTHER_3390.1270.126", &["1:COIL1 2:COIL2", "3:C 4:NO"]),
        (
            "GUENTHER_3390.1272.126",
            &["1:COIL1 2:COIL2", "3:C 4:NO", "5:C 6:NO"],
        ),
        ("GUENTHER_3390.4270.126", &["1:COIL+ 2:COIL-", "3:C 4:NC"]),
        ("MEDER_BE05-1B85-BV539", &["1:COIL+ 2:COIL-", "3:C 4:NC"]),
        (
            "MEDER_BE05-2A85-P",
            &["2:COIL1 13:COIL2", "5:C 7:NO", "10:C 12:NO"],
        ),
        (
            "MEDER_BE05-2E85-M",
            &[
                "1:COIL1+ 2:COIL1-",
                "1':COIL2+ 2':COIL2-",
                "3:C 4:NO",
                "5:C 6:NO",
            ],
        ),
    ];
    for &(suffix, units) in cases {
        let item = find(&items, &format!("REL_{suffix}"))?;
        for (unit, expected) in (1_u16..).zip(units) {
            let dip_contact = unit == 2 && suffix == "CELDUC_D31Ax100";
            let bonds: &[&[&str]] = if dip_contact {
                &[&["1", "14"], &["7", "8"]]
            } else {
                &[]
            };
            let drawing = verify_bonded_styles(item, unit, &saved, bonds)?;
            assert_eq!(
                drawing.pins.len(),
                expected.split_whitespace().count(),
                "{suffix}"
            );
            for role in expected.split_whitespace() {
                let (number, name) = role.split_once(':').ok_or("invalid contact role")?;
                // NC on a break contact is a functional pin, unlike the two unused DIP sites.
                let kind = if dip_contact && matches!(number, "9" | "13") {
                    "no_connect"
                } else {
                    "passive"
                };
                check(&drawing, number, name, kind)?;
            }
        }
    }
    Ok(())
}
