use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_bonded_styles;

#[test]
fn meder_coils_poles_and_screen_groups_survive_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("meder.tsm");
    let items = library("Relays")?;
    let crr = "10:C 5:NO 1:- 4:- 6:- 7:- 8:- 9:-";
    let hi = "3:COIL1 5:COIL2 4:- 6:-";
    let cases: &[(&str, &[&str])] = &[
        (
            "CRF-1A",
            &["2:COIL1 3:COIL2 7:- 8:-", "10:C 5:NO 1:SH 4:SH 6:SH 9:SH"],
        ),
        ("CRR3-1AS", &["2:COIL1 3:COIL2", crr]),
        ("CRR03-1AS", &["2:COIL1 3:COIL2", crr]),
        ("CRR05-1AS", &["2:COIL1 3:COIL2", crr]),
        (
            "DIL12-2C90-63L",
            &["7:COIL1 8:COIL2", "12:C 2:NC 13:NO", "3:C 1:NC 14:NO"],
        ),
        (
            "DIP05-2A72-21L",
            &["2:COIL1 6:COIL2 9:- 13:-", "1:C 7:NO", "8:C 14:NO"],
        ),
        ("KT05-1A-40L-SMD", &["4:COIL1 3:COIL2", "1:C 2:NO"]),
        ("HI05-1A66", &[hi, "1:C 2:NO"]),
        ("HI05-1A75", &[hi, "1:C 2:NO"]),
        ("LI12-1A85", &["9:COIL1 10:COIL2", "1:C 6:NO"]),
        ("SHV05-1A85-78L3K", &["2:COIL1 3:COIL2", "1:C 4:NO"]),
    ];
    for &(suffix, units) in cases {
        let item = find(&items, &format!("REL_MEDER_{suffix}"))?;
        for (unit, expected) in (1_u16..).zip(units) {
            let bonds: &[&[&str]] = if suffix == "CRF-1A" && unit == 2 {
                &[&["1", "4", "6", "9"]]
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
                // A dash marks an unused site. NC by itself describes a closed throw.
                if name == "-" {
                    check(&drawing, number, "NC", "no_connect")?;
                } else {
                    check(&drawing, number, name, "passive")?;
                }
            }
        }
    }
    Ok(())
}
