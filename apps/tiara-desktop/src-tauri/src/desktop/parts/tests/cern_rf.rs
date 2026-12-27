use super::cern::{check, find, library};
use super::wiring::{probe_groups, probe_unit};
use super::{Asset, Fixture};
use tiara_parts::drawing::Geometry;

#[test]
fn reed_relay_diode_faces_positive_coil_and_contact_stays_isolated() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("reed.tsm");
    let items = library("Relays")?;
    let relay = find(&items, "REL_COTO_9117-XX-11")?;
    let (_, coil) = probe_unit(relay, 1, 1, &[], &path)?;
    assert_eq!(coil.pins.len(), 2);
    check(&coil, "1", "COIL+", "passive")?;
    check(&coil, "2", "COIL-", "passive")?;
    // Coto 9117, note 2. The triangle points left onto the cathode bar on pin 1's side.
    let segments: Vec<_> = coil
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    assert!(segments.iter().any(|points| {
        matches!(points, [base, [tip, y], opposite, end]
            if base == end && base[0] == opposite[0] && tip < &base[0]
                && segments.iter().any(|line| matches!(line, [[a, top], [b, bottom]]
                    if a == tip && b == tip && top.min(bottom) < y && y < top.max(bottom))))
    }));
    let (_, contact) = probe_unit(relay, 2, 1, &[], &path)?;
    assert_eq!(contact.pins.len(), 2);
    check(&contact, "4", "C", "passive")?;
    check(&contact, "3", "NO", "passive")
}

#[test]
fn differential_filter_has_two_distinct_outputs_and_two_ground_lands() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("filter.tsm");
    let items = library("Inductors & Transformers")?;
    let filter = find(&items, "FIL_MINI-CIRCUITS_DLFCN-290")?;
    let (_, body) = probe_unit(filter, 1, 1, &[], &path)?;
    assert_eq!(body.pins.len(), 6);
    for (number, name) in [
        ("1", "RFIN1"),
        ("6", "RFIN2"),
        ("3", "RFOUT1"),
        ("4", "RFOUT2"),
        ("2", "GND"),
        ("5", "GND"),
    ] {
        check(&body, number, name, "passive")?;
    }
    Ok(())
}

#[test]
fn paired_emitters_share_a_net_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("emitter.tsm");
    let items = library("Transistors")?;
    let transistor = find(&items, "BFP720")?;
    let (_, body) = probe_groups(transistor, 1, 1, &[], &path, &[&["2", "4"]])?;
    assert_eq!(body.pins.len(), 4);
    for (pad, name) in [("1", "B"), ("2", "E"), ("3", "C"), ("4", "E")] {
        check(&body, pad, name, "passive")?;
    }
    Ok(())
}

#[test]
fn planar_cores_are_board_parts_without_electrical_terminals() -> Result<(), String> {
    let items = library("Inductors & Transformers")?;
    for name in ["Core_E", "Core_I"] {
        let Asset::Symbol(core) = &find(&items, name)?.asset else {
            return Err(name.to_owned());
        };
        assert!(core.exclude_from_sim && core.on_board && core.include_in_bom);
        assert!(core.pins.is_empty());
    }
    Ok(())
}
