use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_bonded_styles;

#[test]
fn relay_contact_forms_bonds_and_drivers_survive_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("relays.tsm");
    let items = library("Relays")?;
    let cases: &[(&str, &[&str])] = &[
        (
            "LITTELFUSE_HE721C2400",
            &["2:COIL1 6:COIL2 9:NC 13:NC", "7:C 8:C 1:NC 14:NO"],
        ),
        (
            "MAGNECRAFT_W171DIP-L",
            &["2:COIL+ 6:COIL- 9:NC 13:NC", "1:C 7:NO", "14:C 8:NO"],
        ),
        ("MALUSKA_FRS1", &["5:COIL1 8:COIL2", "1:C 12:C 7:NC 6:NO"]),
        (
            "KEMET_EC2_NU",
            &["1:COIL+ 12:COIL-", "4:C 3:NC 5:NO", "9:C 10:NC 8:NO"],
        ),
        (
            "TELEDYNE_172D",
            &["4:COIL+ 8:COIL-", "1:C 3:NC 2:NO", "7:C 5:NC 6:NO"],
        ),
        (
            "TELEDYNE_712TN",
            &["1:V+ 10:B 9:E", "2:C 4:NC 3:NO", "8:C 6:NC 7:NO"],
        ),
        (
            "TELEDYNE_732",
            &["1:COIL1 9:COIL2", "2:C 4:NC 3:NO", "8:C 6:NC 7:NO"],
        ),
        (
            "HONGFA_HF115F-2Z4",
            &["1:COIL1 2:COIL2", "5:C 3:NC 7:NO", "6:C 4:NC 8:NO"],
        ),
        ("HONGFA_HF118F-1H5", &["1:COIL1 2:COIL2", "3:C 4:NO"]),
        ("ZETTLER_AZ2150-1A", &["1:COIL1 2:COIL2", "4:C 5:NO"]),
        (
            "ZETTLER_AZ733W-2AE",
            &["8:COIL1 1:COIL2", "3:C 4:NO", "6:C 5:NO"],
        ),
    ];
    for &(suffix, units) in cases {
        let item = find(&items, &format!("REL_{suffix}"))?;
        for (unit, expected) in (1_u16..).zip(units) {
            let bonds: &[&[&str]] = match (suffix, unit) {
                ("LITTELFUSE_HE721C2400", 2) => &[&["7", "8"]],
                ("MALUSKA_FRS1", 2) => &[&["1", "12"]],
                _ => &[],
            };
            let drawing = verify_bonded_styles(item, unit, &saved, bonds)?;
            assert_eq!(
                drawing.pins.len(),
                expected.split_whitespace().count(),
                "{suffix}"
            );
            for role in expected.split_whitespace() {
                let (number, name) = role.split_once(':').ok_or("invalid contact role")?;
                let kind = match (unit, name) {
                    (1, "NC") => "no_connect", // Unused DIP leads, distinct from break contacts.
                    (1, "V+" | "E") => "power_in",
                    (1, "B") => "input",
                    _ => "passive",
                };
                check(&drawing, number, name, kind)?;
            }
        }
    }
    Ok(())
}
