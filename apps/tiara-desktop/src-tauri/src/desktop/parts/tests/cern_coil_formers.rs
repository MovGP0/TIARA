use super::cern::{check, find, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

// A bare former positions individual conductors. No winding exists yet.
// Dashes represent a vacant row, not a renumbered or hidden terminal.
fn verify_terminals(iec: &Drawing, rows: &str) -> Result<(), String> {
    let mut count = 0;
    let mut terminals = 0;
    for (row, number) in (1..).zip(rows.split_whitespace()) {
        if number == "-" {
            continue;
        }
        count += 1;
        let mounting = number.starts_with("MECH");
        check(
            iec,
            number,
            number,
            if mounting { "no_connect" } else { "passive" },
        )?;
        let pin = iec.terminal(number).ok_or("missing former terminal")?;
        let y = -row * 2_540_000;
        assert_eq!(pin.position_nm, [-5_080_000, y]);
        assert_eq!(pin.angle, 0);
        assert_eq!(pin.shape, "line");
        assert!(!pin.hidden);
        if !mounting {
            terminals += 1;
            assert!(iec.artwork.graphics.iter().any(|g|g.fill==Fill::None && matches!(g.geometry,Geometry::Circle{center,..} if center[0]>0 && center[1]==y)));
        }
    }
    assert_eq!(iec.pins.len(), count);
    assert_eq!(
        iec.artwork
            .graphics
            .iter()
            .filter(|g| matches!(g.geometry, Geometry::Circle { .. }))
            .count(),
        terminals
    );
    Ok(())
}

#[test]
fn unwound_formers_keep_two_banks_of_separate_terminals() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("former.tsm");
    let items = library("Inductors & Transformers")?;
    for (name, first, second) in [
        (
            "Coil_Former_ETD54",
            "1 2 3 4 5 6 7 8 9 10 11",
            "22 21 20 19 18 17 16 15 14 13 12",
        ),
        ("Coil_Former_RM10_12pin", "1 2 3 10 11 12", "6 5 4 9 8 7"),
        ("Coil_Former_RM10_8pin", "1 3 10 12", "6 4 9 7"),
        (
            "Coil_Former_RM6_12pin +2",
            "1 2 3 4 5 6 - MECH1",
            "12 11 10 9 8 7 - MECH2",
        ),
        ("Coil_Former_RM6_4pin", "6 - 2", "5 - 3"),
        ("Coil_Former_RM6_6pin", "6 1 2", "5 4 3"),
        ("Coil_Former_RM7_8pin", "1 6 7 8", "2 3 4 5"),
        ("Coil_Former_RM8", "10 11 12 1 2 3", "9 8 7 6 5 4"),
        ("Coil_Former_RM8_5pin", "- 11 - 1 2", "- 8 - - 5"),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert!(symbol.exclude_from_sim);
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
        assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
        for (unit, rows) in [(1, first), (2, second)] {
            let (a, standard) = probe_unit(item, unit, 1, &[], &saved)?;
            let (b, iec) = probe_unit(item, unit, 2, &[], &saved)?;
            assert_eq!(a, b, "{name} unit {unit}");
            assert_eq!(standard.pins, iec.pins);
            verify_terminals(&iec, rows)?;
        }
    }
    Ok(())
}
