use super::super::reference::iec_prefix;
use super::cern::{check, find, library};
use super::wiring::verify_wired_styles;
use super::{Asset, Fixture};
use tiara_parts::drawing::{Fill, Geometry};

#[test]
fn relay_contact_examples_use_passive_common_and_throw_terminals() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("contacts.tsm");
    let items = library("Relays")?;
    for (form, closed, open) in [
        ("SPST Form A", None, Some("4")),
        ("SPST Form B", Some("4"), None),
        ("SPDT Form C", Some("4"), Some("5")),
    ] {
        let item = find(&items, &format!("Exemple Contact {form}"))?;
        let body = verify_wired_styles(item, 1, &saved)?;
        check(&body, "3", "C", "passive")?;
        assert_eq!(
            body.pins.len(),
            1 + usize::from(closed.is_some()) + usize::from(open.is_some())
        );
        if let Some(number) = closed {
            check(&body, number, "NC", "passive")?;
        }
        if let Some(number) = open {
            check(&body, number, "NO", "passive")?;
        }
        // The fixed contact extends across the blade only on the closed side.
        let stops=body.artwork.graphics.iter().filter(|g|matches!(&g.geometry,
            Geometry::Polyline{points} if points.len()==3 && points[1][0]==points[2][0] && points[1][1]!=points[2][1])).count();
        assert_eq!(stops, usize::from(closed.is_some()), "{form}");
    }
    Ok(())
}

#[test]
fn polarized_example_actuators_show_the_magnet_independently_of_the_diode() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("coil.tsm");
    let items = library("Relays")?;
    for (name, polarized, clamp) in [
        ("Non Polarized Coil", false, false),
        ("Polarized Coil", true, false),
        ("Polarized Coil With Diode", true, true),
    ] {
        let item = find(&items, &format!("Exemple {name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        // An example winding alone has no known signal or power application.
        assert_eq!(symbol.field("Reference"), "RL");
        assert_eq!(iec_prefix(symbol), None);
        let body = verify_wired_styles(item, 1, &saved)?;
        assert_eq!(body.pins.len(), 2);
        check(
            &body,
            "1",
            if polarized { "COIL+" } else { "COIL" },
            "passive",
        )?;
        check(
            &body,
            "2",
            if polarized { "COIL-" } else { "COIL" },
            "passive",
        )?;
        let graphics = &body.artwork.graphics;
        let magnets = graphics
            .iter()
            .filter(|g| {
                g.fill == Fill::Outline
                    && matches!(&g.geometry,
            Geometry::Polyline{points} if points.len()==9 && points.first()==points.last())
            })
            .count();
        assert_eq!(magnets, usize::from(polarized));
        // The cathode is on the left, facing positive pin 1.
        let cathode=graphics.iter().any(|g|matches!(&g.geometry,
            Geometry::Polyline{points} if points.len()==2 && points[0][0]==4_445_000 && points[1][0]==points[0][0]));
        let diode=graphics.iter().any(|g|matches!(&g.geometry,
            Geometry::Polyline{points} if points.len()==4 && points[0]==points[3] && points[1][0]==4_445_000 && points[0][0]>points[1][0]));
        assert_eq!((cathode, diode), (clamp, clamp));
    }
    Ok(())
}
