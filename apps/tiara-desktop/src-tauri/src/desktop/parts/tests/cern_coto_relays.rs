use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_bonded_styles;

#[test]
fn coto_coils_contacts_and_screens_survive_wiring_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("reed.tsm");
    let items = library("Relays")?;
    // Each entry describes one independent physical unit. A contact at rest is
    // mechanical, never a permanent net tie. Only documented screens are bonded.
    let unpolarized = "1:COIL1 2:COIL2";
    let shielded = "5:C 6:NO 3:SH 4:SH";
    let coax = "5:C 6:NO 3:SH 4:SH 7:SH 8:SH";
    let changeover = "6:C 3:NC 5:NO 4:SH 7:SH 8:SH";
    let cases: &[(&str, &[&str], &[&str])] = &[
        ("2341", &["1:COIL- 3:COIL+", "8:C 4:NC 5:NO 6:SH"], &[]),
        (
            "2377-05-020",
            &["2:COIL1 3:COIL2", "1:C 4:NO 6:SH", "5:C 8:NO 7:SH"],
            &[],
        ),
        (
            "9092-XX-11",
            &["3:COIL+ 4:COIL-", "6:C 1:NO", "5:C 2:NO"],
            &[],
        ),
        ("9105", &[unpolarized, "3:C 4:NO"], &[]),
        ("9117-XX-10", &[unpolarized, "4:C 3:NO"], &[]),
        ("9117-XX-11", &["1:COIL+ 2:COIL-", "4:C 3:NO"], &[]),
        ("9270-05-00", &[unpolarized, shielded], &["3", "4"]),
        ("9814-03-20", &[unpolarized, coax], &["3", "4", "7", "8"]),
        ("9814-05-00", &[unpolarized, coax], &["3", "4", "7", "8"]),
        ("9852-05-00", &[unpolarized, changeover], &["4", "7", "8"]),
        ("9852-05-20", &[unpolarized, changeover], &["4", "7", "8"]),
        ("9901-05-20", &[unpolarized, "5:C 6:NO"], &[]),
        ("9913", &[unpolarized, "3:C 4:NO"], &[]),
    ];
    for &(suffix, units, screen) in cases {
        let item = find(&items, &format!("REL_COTO_{suffix}"))?;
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
