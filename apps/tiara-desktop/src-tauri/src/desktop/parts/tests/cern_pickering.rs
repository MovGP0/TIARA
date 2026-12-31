use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_bonded_styles;

#[test]
fn pickering_coils_contacts_and_screens_survive_wiring_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("reed.tsm");
    let items = library("Relays")?;
    // Each entry describes one independent physical unit. A contact at rest is
    // mechanical, never a permanent net tie. Only documented screens are bonded.
    let cases: &[(&str, &[&str], &[&str])] = &[
        (
            "103G",
            &["3:COIL+ 5:COIL-", "1:NO 7:C 2:SH 6:SH"],
            &["2", "6"],
        ),
        ("104-2-A", &["3:COIL+ 4:COIL-", "1:NO 6:C", "2:NO 5:C"], &[]),
        ("107-2-A", &["3:COIL+ 5:COIL-", "6:C 2:NO", "7:C 1:NO"], &[]),
        (
            "107-2-C-5/3D",
            &["5:COIL+ 7:COIL-", "8:C 4:NC 3:NO", "9:C 1:NC 2:NO"],
            &[],
        ),
        ("112-1-A", &["2:COIL+ 3:COIL-", "4:C 1:NO"], &[]),
        ("113-1-C-5/3D", &["3:COIL+ 4:COIL-", "6:C 2:NC 1:NO"], &[]),
        ("114-1-A", &["3:COIL+ 5:COIL-", "7:C 1:NO"], &[]),
        ("116-1-A-5/2", &["1:COIL1 2:COIL2", "4:C 3:NO"], &[]),
        (
            "200RF50-1-A-12/2D",
            &["4:COIL+ 5:COIL-", "7:C 2:NO 1:SH 3:SH 6:SH 8:SH"],
            &["1", "3", "6", "8"],
        ),
        (
            "200RF50-1-A-5/2D",
            &["4:COIL+ 5:COIL-", "7:C 2:NO 1:SH 3:SH 6:SH 8:SH"],
            &["1", "3", "6", "8"],
        ),
        ("219-1-A", &["4:COIL1 3:COIL2", "2:C 1:NO"], &[]),
        ("219-1-B-D", &["4:COIL+ 3:COIL-", "2:C 1:NC"], &[]),
    ];
    for &(suffix, units, screen) in cases {
        let item = find(&items, &format!("REL_PICKERING_{suffix}"))?;
        for (unit, expected) in (1_u16..).zip(units) {
            let group = [screen];
            let bonds = if unit == 2 && !screen.is_empty() {
                &group[..]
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
                check(&drawing, number, name, "passive")?;
            }
        }
    }
    Ok(())
}
