use super::cern::{check, find, library};
use super::wiring::{verify_bonded_styles, verify_wired_styles};
use super::{Asset, Fixture};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

fn labels(drawing: &Drawing) -> Vec<&str> {
    drawing
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect()
}

fn magnets(drawing: &Drawing) -> usize {
    drawing.artwork.graphics.iter().filter(|g|g.fill==Fill::Outline && matches!(&g.geometry,Geometry::Polyline{points} if points.len()==9 && points.first()==points.last())).count()
}

#[test]
fn enerdis_separates_trigger_from_supply_and_preserves_four_independent_poles() -> Result<(), String>
{
    let f = Fixture::new()?;
    let saved = f.0.join("enerdis.tsm");
    let items = library("Relays")?;
    let fast = find(&items, "REL_ENERDIS_F-OK B")?;
    let off_delay = find(&items, "REL_ENERDIS_OKTMS4R")?;
    let body = verify_bonded_styles(fast, 1, &saved, &[&["D1", "D2"], &["D3", "D4"]])?;
    assert_eq!(magnets(&body), 0);
    for (number, name) in [
        ("D1", "COIL+"),
        ("D2", "COIL+"),
        ("D3", "COIL-"),
        ("D4", "COIL-"),
    ] {
        check(&body, number, name, "passive")?;
    }
    let timer = verify_wired_styles(off_delay, 1, &saved)?;
    check(&timer, "1B", "CTRL+", "input")?;
    check(&timer, "2B", "V+", "power_in")?;
    check(&timer, "1A", "V-", "power_in")?;
    check(&timer, "2A", "NC", "no_connect")?;
    assert!(
        timer
            .artwork
            .graphics
            .iter()
            .any(|g| g.fill == Fill::Outline
                && matches!(&g.geometry,Geometry::Polyline{points} if points.len()==5))
    );
    for (pole, [common, closed, open]) in (1_u16..).zip([
        ["3B", "5B", "4B"],
        ["6B", "8B", "7B"],
        ["3A", "5A", "4A"],
        ["6A", "8A", "7A"],
    ]) {
        let bridge = verify_wired_styles(fast, pole + 1, &saved)?;
        let delayed = verify_wired_styles(off_delay, pole + 1, &saved)?;
        for (prefix, number, role) in [("B", common, "C"), ("A", closed, "NC"), ("C", open, "NO")] {
            check(&bridge, &format!("{prefix}{pole}"), role, "passive")?;
            check(&delayed, number, role, "passive")?;
        }
        assert!(
            delayed
                .artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry, Geometry::Arc { .. }))
        );
    }
    Ok(())
}

#[test]
fn selectron_socket_has_two_contacts_and_three_unused_sites() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("selectron.tsm");
    let items = library("Relays")?;
    let item = find(&items, "REL_SELECTRON_EMRSU21L")?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert!(symbol.exclude_from_sim && symbol.on_board && symbol.include_in_bom);
    let groups: &[&[&str]] = &[
        &["2", "10", "+", "-", "U<", "U<>"],
        &["11", "8", "9"],
        &["5   6   7", "Unused"],
        &["1", "4", "3"],
    ];
    for (unit, want) in (1_u16..).zip(groups) {
        let drawing = verify_wired_styles(item, unit, &saved)?;
        assert!(drawing.pins.is_empty());
        assert_eq!(labels(&drawing), *want);
        if unit == 3 {
            assert!(
                drawing
                    .artwork
                    .graphics
                    .iter()
                    .all(|g| matches!(&g.geometry, Geometry::Text { .. }))
            );
        }
    }
    Ok(())
}

#[test]
fn kuep_both_layouts_use_polarity_on_the_load_only() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("kuep.tsm");
    let items = library("Relays")?;
    for (suffix, contact) in [("", 2), (" [alt]", 1)] {
        let item = find(&items, &format!("REL_TYCO KUEP 1 Form X{suffix}"))?;
        let winding = verify_wired_styles(item, 1, &saved)?;
        let load = verify_wired_styles(item, contact, &saved)?;
        assert_eq!(magnets(&winding), 0);
        for pad in ["A1", "A2"] {
            check(&winding, pad, pad, "passive")?;
        }
        check(&load, "4", "LOAD-", "passive")?;
        check(&load, "6", "LOAD+", "passive")?;
        for pad in ["1", "2", "3", "5", "7", "8", "9"] {
            check(&load, pad, "NC", "no_connect")?;
        }
        assert_eq!(load.pins.len(), if contact == 1 { 11 } else { 9 });
        assert_eq!(
            load.artwork
                .graphics
                .iter()
                .filter(|g| g.stroke.pattern == "dash")
                .count(),
            usize::from(contact == 1)
        );
    }
    Ok(())
}

#[test]
fn fcb_and_jwd_use_polarized_actuators_and_distinct_contact_sets() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("polar.tsm");
    let items = library("Relays")?;
    let fcb = find(&items, "REL_TYCO_FCB-205-BZ1")?;
    let jwd = find(&items, "REL_TYCO_JWD Form B")?;
    for (item, pos, neg) in [(fcb, "X1", "X2"), (jwd, "2", "6")] {
        let coil = verify_wired_styles(item, 1, &saved)?;
        assert_eq!(magnets(&coil), 1);
        check(&coil, pos, "COIL+", "passive")?;
        check(&coil, neg, "COIL-", "passive")?;
        if pos == "2" {
            for n in ["9", "13"] {
                check(&coil, n, "NC", "no_connect")?;
            }
        }
    }
    for (unit, letter) in [(2, "A"), (3, "B")] {
        let pole = verify_wired_styles(fcb, unit, &saved)?;
        for (n, role) in [(2, "C"), (3, "NC"), (1, "NO")] {
            check(&pole, &format!("{letter}{n}"), role, "passive")?;
        }
    }
    let reed = verify_bonded_styles(jwd, 2, &saved, &[&["1", "14"], &["7", "8"]])?;
    for (pad, role) in [("1", "C"), ("14", "C"), ("7", "NC"), ("8", "NC")] {
        check(&reed, pad, role, "passive")?;
    }
    Ok(())
}
