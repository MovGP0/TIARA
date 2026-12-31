use super::cern::{check, find, library};
use super::wiring::{probe_unit, verify_wired_styles};
use super::{Asset, Fixture, Item};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const PITCH: i32 = 2_540_000;

fn verified(item: &Item, unit: u16, file: &Path) -> Result<Drawing, String> {
    let (ends, _) = probe_unit(item, unit, 1, &[], file)?;
    let (iec, body) = probe_unit(item, unit, 2, &[], file)?;
    assert_eq!(ends, iec);
    assert_eq!(body.style_name, "IEC 60617");
    assert!(body.bonds.is_empty() && body.supplies.is_empty());
    assert!(body.artwork.show_numbers && !body.artwork.show_names);
    for pin in &body.pins {
        assert!(!pin.hidden);
        assert_eq!(pin.shape, "line");
        let [x, y] = pin.position_nm;
        let l = pin.length_nm;
        let tip = match pin.angle {
            0 => [x + l, y],
            180 => [x - l, y],
            90 => [x, y + l],
            270 => [x, y - l],
            _ => return Err(pin.number.clone()),
        };
        assert_eq!(
            body.artwork
                .graphics
                .iter()
                .filter(|g| matches!(g.geometry,Geometry::Arc{mid,..} if mid==tip))
                .count(),
            1,
            "{} pad {}",
            item.name,
            pin.number
        );
    }
    let alternate = match item.name.as_str() {
        "PGA225" => "IEC 60617 Aries 15001",
        "IRONWOOD_SK-MGA17_208-01" | "IRONWOOD_SK-MGA17_208-01_a" => "IEC 60617 mirrored",
        _ => return Ok(body),
    };
    let (other, view) = probe_unit(item, unit, 3, &[], file)?;
    assert_eq!(ends, other);
    assert_eq!(view.style_name, alternate);
    assert_eq!(view.pins, body.pins);
    assert_ne!(view.artwork, body.artwork);
    Ok(body)
}

#[test]
fn populated_grid_sites_keep_wire_coordinates_and_unique_names() -> Result<(), String> {
    let items = library("Sockets")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("matrix.tsm");
    for (name, size, total, length) in [
        ("BGA193", 15, 193, 3),
        ("BGA196", 14, 196, 3),
        ("BGA257", 17, 257, 2),
        ("BGA289", 17, 289, 2),
        ("BGA400", 20, 400, 3),
        ("PGA225", 15, 225, 3),
    ] {
        let item = find(&items, name)?;
        let mut ordinal = 0;
        for (row, letter) in (1_u16..=size).zip("ABCDEFGHJKLMNPRTUVWY".chars()) {
            let body = verified(item, row, &saved)?;
            let mut count = 0;
            for column in 1..=size {
                let number = format!("{letter}{column}");
                // Sparse packages lack only the perimeter of the central 9 by 9 square.
                let middle = size.div_ceil(2);
                if matches!(total, 193 | 257)
                    && row.abs_diff(middle).max(column.abs_diff(middle)) == 4
                {
                    assert!(body.terminal(&number).is_none());
                    continue;
                }
                count += 1;
                ordinal += 1;
                check(&body, &number, &ordinal.to_string(), "passive")?;
                let pin = body.terminal(&number).ok_or("missing contact")?;
                assert_eq!(
                    pin.position_nm,
                    [-length * PITCH, -i32::from(column) * PITCH]
                );
                assert_eq!((pin.angle, pin.length_nm), (0, length * PITCH));
            }
            assert_eq!(body.pins.len(), count);
            let circles = body
                .artwork
                .graphics
                .iter()
                .filter(|g| matches!(g.geometry, Geometry::Circle { .. }));
            assert_eq!(
                circles.clone().filter(|g| g.fill == Fill::Outline).count(),
                count
            );
            assert_eq!(circles.filter(|g| g.fill == Fill::None).count(), total);
        }
        assert_eq!(ordinal, total);
    }
    Ok(())
}

#[test]
fn ironwood_footprint_views_preserve_both_schematic_layouts() -> Result<(), String> {
    let items = library("Sockets")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("ironwood.tsm");
    let single = verified(find(&items, "IRONWOOD_SK-MGA17_208-01_a")?, 1, &saved)?;
    assert_eq!(single.pins.len(), 208);
    for bank in 0..4 {
        let body = verified(find(&items, "IRONWOOD_SK-MGA17_208-01")?, bank + 1, &saved)?;
        assert_eq!(body.pins.len(), 52);
        for row in 1..=52 {
            let pad = (52 * bank + row).to_string();
            for view in [&body, &single] {
                check(view, &pad, &pad, "passive")?;
            }
            let lead = body.terminal(&pad).ok_or("missing bank contact")?;
            let i = i32::from(row);
            assert_eq!(lead.position_nm, [-2 * PITCH, -i * PITCH]);
            let (x, y, angle) = match bank {
                0 => (-2, -4 - i, 0),
                1 => (4 + i, -63, 90),
                2 => (63, i - 57, 180),
                _ => (56 - i, 2, 270),
            };
            let pin = single.terminal(&pad).ok_or("missing grid contact")?;
            assert_eq!(
                (pin.position_nm, pin.angle),
                ([x * PITCH, y * PITCH], angle)
            );
        }
    }
    Ok(())
}

#[test]
fn socket_accessories_do_not_create_contacts_or_simulation_nodes() -> Result<(), String> {
    let items = library("Sockets")?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("overlay.tsm");
    for name in ["SOCKET NoPin", "SOCKET NoPin+C", "SOCKET Clam NoPin"] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.into());
        };
        assert!(
            symbol.pins.is_empty()
                && symbol.exclude_from_sim
                && symbol.on_board
                && symbol.include_in_bom
        );
        let body = verify_wired_styles(item, 1, &saved)?;
        assert!(body.pins.is_empty() && !body.artwork.graphics.is_empty());
    }
    Ok(())
}
