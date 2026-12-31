use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::verify_wired_styles;
use tiara_parts::drawing::{Drawing, Geometry};

fn contacts(drawing: &Drawing) -> usize {
    // A socket opens toward the mating contact. A fillet turns through
    // only a quarter circle, so its endpoints do not share an x value.
    drawing
        .artwork
        .graphics
        .iter()
        .filter(|g| {
            matches!(&g.geometry,
        Geometry::Arc{start,mid,end} if start[0]==end[0] && start[0]!=mid[0] && start[1]!=end[1])
        })
        .count()
}

#[test]
fn separate_socket_contacts_survive_both_styles_and_wired_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("sockets.tsm");
    let items = library("Relays")?;
    for (name, expected) in [
        ("FINDER_93.11", 3),
        ("FINDER_93.11_a", 5),
        ("FINDER_94.12", 2),
        ("FINDER_94.12_a", 8),
        ("FINDER_94.13", 2),
        ("FINDER_94.14", 2),
        ("FINDER_94.14_a", 14),
        ("FINDER_97.12", 2),
        ("OMRON_P2R-08P", 8),
        ("PANASONIC_SFS4-PS", 10),
        ("PANASONIC_SFS4-PS [alt]", 10),
        ("TYCO_27E046", 2),
        ("TYCO_27E046 [alt]", 2),
        ("TYCO_27E129", 16),
        ("TYCO_RP78602", 8),
    ] {
        let item = find(&items, &format!("RELS_{name}"))?;
        let body = verify_wired_styles(item, 1, &path)?;
        assert_eq!(body.pins.len(), expected, "{name}");
        assert_eq!(
            contacts(&body),
            expected - usize::from(name == "FINDER_93.11"),
            "{name}"
        );
        for pin in &body.pins {
            let spare = name == "FINDER_93.11" && pin.number == "12";
            assert_eq!(
                pin.electrical,
                if spare { "no_connect" } else { "passive" },
                "{name}"
            );
        }
        if name.starts_with("TYCO_27E046") {
            for pad in ["A1", "A2"] {
                check(&body, pad, pad, "passive")?;
            }
        }
        if name.starts_with("PANASONIC_") {
            let first = body.terminal("1").ok_or("missing winding site")?;
            assert_eq!(
                first.position_nm[0],
                if name.ends_with("[alt]") {
                    15_240_000
                } else {
                    0
                }
            );
        }
        if name == "TYCO_27E129" {
            let ninth = body.terminal("9").ok_or("missing R10 terminal")?;
            assert_eq!(ninth.position_nm[0], 0);
            assert_eq!(ninth.angle, 0);
        }
    }
    Ok(())
}

#[test]
fn separate_units_and_socket_accessories_do_not_invent_conductors() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("contacts.tsm");
    let items = library("Relays")?;
    let accessory = verify_wired_styles(find(&items, "RELS NoPin")?, 1, &path)?;
    assert!(accessory.pins.is_empty());
    assert_eq!(contacts(&accessory), 1);
    let circular = find(&items, "RELS_TYCO_1415044-1")?;
    let super::Asset::Symbol(face) = &circular.asset else {
        return Err(circular.name.clone());
    };
    // The mating diagram is an overview, never a twelfth electrical unit.
    assert!(face.pins.iter().all(|pin| pin.unit > 1));
    let holes = face
        .artwork
        .graphics
        .iter()
        .filter(|g| g.unit == 1 && g.style == 2 && matches!(&g.geometry, Geometry::Circle { .. }))
        .count();
    assert_eq!(holes, 13); // Eleven receptacles plus the rim and keyway.
    for terminal in 1_u16..=11 {
        let body = verify_wired_styles(circular, terminal + 1, &path)?;
        assert_eq!(body.pins.len(), 1);
        assert_eq!(contacts(&body), 1);
        let number = terminal.to_string();
        check(&body, &number, &number, "passive")?;
    }
    let socket = find(&items, "RELS_PANASONIC_S")?;
    for (unit, pair) in (1_u16..).zip([[1, 12], [3, 2], [4, 5], [9, 8], [10, 11], [6, 7]]) {
        let body = verify_wired_styles(socket, unit, &path)?;
        assert_eq!(body.pins.len(), 2);
        assert_eq!(contacts(&body), 2);
        for n in pair {
            let number = n.to_string();
            check(&body, &number, &number, "passive")?;
        }
    }
    Ok(())
}
