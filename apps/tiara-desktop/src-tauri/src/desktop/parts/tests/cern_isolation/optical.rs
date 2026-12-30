use super::{Fixture, check, library, probe_groups};

// The table follows the package pin maps, keeping pad numbers independent of
// the order of the drawing primitives. Fields after the label override the
// default passive electrical type and line shape.
#[test]
fn cern_optical_package_pins_and_wiring_survive_both_views() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("optical.tsm");
    let items = library("Optocouplers")?;
    let mut contacts = 0;
    assert_eq!(items.len(), 98);
    for row in include_str!("optical.tsv").lines() {
        let mut fields = row.split('\t');
        let name = fields.next().ok_or(row)?;
        let unit = fields.next().ok_or(row)?.parse::<u16>().map_err(|_| row)?;
        let pins = fields.next().ok_or(row)?;
        let item = items.iter().find(|row| row.name == name).ok_or(name)?;
        let groups: &[&[&str]] = match name {
            "Optocoupler Type9" => &[&["5", "6"]],
            "Optocoupler Type17" | "Optocoupler Type34" => &[&["6", "7"]],
            "TLP3910" => &[&["4", "5"]],
            // The common nets here are external, from the two stacked pairs.
            "OPTO-150" => &[&["1", "2"], &["3", "4"]],
            "Optocoupler x4 Type5" => &[&["16", "9"], &["10", "15"]],
            _ => &[],
        };
        let (standard, first) = probe_groups(item, unit, 1, &[], &saved, groups)?;
        let (iec, second) = probe_groups(item, unit, 2, &[], &saved, groups)?;
        assert_eq!(standard, iec, "{name} unit {unit}");
        for body in [&first, &second] {
            if name == "HCPL-7720" {
                assert!(body.terminal("3").is_none() && body.terminal("7").is_none());
            }
            assert_eq!(body.pins.len(), pins.split_whitespace().count(), "{name}");
            for pad in pins.split_whitespace() {
                let mut spec = pad.split(':');
                let number = spec.next().ok_or(pad)?;
                let label = spec.next().ok_or(pad)?;
                let role = spec.next().unwrap_or("passive");
                let shape = spec.next().unwrap_or("line");
                check(body, number, label, role)?;
                assert_eq!(
                    body.terminal(number).ok_or(pad)?.shape,
                    shape,
                    "{name} pad {number}"
                );
            }
        }
        contacts += first.pins.len();
    }
    assert_eq!(contacts, 571);
    Ok(())
}
