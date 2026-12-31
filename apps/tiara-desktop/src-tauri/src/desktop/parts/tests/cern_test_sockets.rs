use super::cern::{check, find, library};
use super::wiring::verify_wired_styles;
use super::{Asset, Fixture, Item};
use std::path::Path;
use tiara_parts::Terminal;
use tiara_parts::drawing::{Drawing, Fill, Geometry, Point};

const PITCH: i32 = 2_540_000;

// Project each marker into the pin's frame. The wire joins a socket at
// the arc midpoint or a male contact at the middle of its near edge.
fn markers(body: &Drawing, pin: &Terminal, male: bool) -> usize {
    let local = |[x, y]: Point| {
        let dx = x - pin.position_nm[0];
        let dy = y - pin.position_nm[1];
        match pin.angle {
            0 => [dx, dy],
            90 => [dy, -dx],
            180 => [-dx, -dy],
            270 => [-dy, dx],
            _ => panic!("non-orthogonal contact {}", pin.number),
        }
    };
    let tip = pin.length_nm;
    body.artwork
        .graphics
        .iter()
        .filter(|g| match g.geometry {
            Geometry::Arc { start, mid, end } if !male && g.fill == Fill::None => {
                let [a, b] = local(start);
                let [c, d] = local(end);
                local(mid) == [tip, 0] && a == c && a > tip && b != 0 && b == -d
            }
            Geometry::Rectangle { start, end } if male && g.fill == Fill::Outline => {
                let [a, b] = local(start);
                let [c, d] = local(end);
                a.min(c) == tip && a != c && b != 0 && b == -d
            }
            _ => false,
        })
        .count()
}

fn wired(item: &Item, unit: u16, total: u16, saved: &Path) -> Result<Drawing, String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    assert_eq!(symbol.field("Reference"), "SK", "{name}");
    assert!(
        !symbol.field("Value").is_empty() && !symbol.field("Value").contains('$'),
        "{name}"
    );
    assert_eq!(symbol.pins.len(), usize::from(total), "{name}");
    assert!(
        symbol.bonds.is_empty() && symbol.package_bonds.is_empty(),
        "{name}"
    );
    let body = verify_wired_styles(item, unit, saved)?;
    assert!(
        body.artwork.show_numbers && !body.artwork.show_names,
        "{name}"
    );
    assert!(body.supplies.is_empty() && body.bonds.is_empty(), "{name}");
    let male = name.starts_with("Connector CompactFlash");
    for pin in &body.pins {
        assert_eq!(pin.unit, unit, "{name}");
        assert_eq!(pin.shape, "line", "{name}");
        assert!(!pin.hidden && pin.number_size_nm > 0, "{name}");
        check(&body, &pin.number, &pin.number, "passive")?;
        assert_eq!(markers(&body, pin, male), 1, "{name} pad {}", pin.number);
    }
    Ok(body)
}

fn site(body: &Drawing, pad: u16, x: i32, row: u16, angle: u16) -> Result<(), String> {
    let pin = body
        .terminal(&pad.to_string())
        .ok_or_else(|| format!("missing pad {pad}"))?;
    let at = [x * PITCH, -i32::from(row) * PITCH];
    assert_eq!((pin.position_nm, pin.angle), (at, angle), "pad {pad}");
    assert_eq!(pin.length_nm, 2 * PITCH, "pad {pad}");
    Ok(())
}

#[test]
fn test_socket_banks_preserve_independent_center_contacts() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("banks.tsm");
    let items = library("Sockets")?;
    // IDI's fifth bank carries six distinct probe contacts, 25 through 30.
    for (name, units, rows, extra) in [
        ("IDI_220056-000", 5, 6, 0),
        ("QFN8 Socket", 1, 8, 1),
        ("QFN32 Socket", 4, 8, 1),
        ("QFN56 Socket", 4, 14, 1),
        ("QFN88 Socket", 4, 22, 1),
        ("QFP208 Socket", 4, 52, 0),
    ] {
        let item = find(&items, name)?;
        let total = units * rows + extra;
        for unit in 1..=units {
            let body = wired(item, unit, total, &saved)?;
            for row in 1..=rows {
                site(&body, (unit - 1) * rows + row, -2, row, 0)?;
            }
            if unit == units && extra == 1 {
                site(&body, total, 2, rows + 3, 90)?;
            }
        }
    }
    Ok(())
}

#[test]
fn two_sided_sockets_and_card_headers_keep_their_distinct_orders() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("rows.tsm");
    let items = library("Sockets")?;
    let tsop = find(&items, "TSOP44 Socket")?;
    let a = wired(tsop, 1, 44, &saved)?;
    let b = wired(tsop, 2, 44, &saved)?;
    for row in 1..=22 {
        site(&a, row, -2, row, 0)?;
        // The second unit starts 43, 44, 42, then descends to 23.
        let pad = match row {
            1 => 43,
            2 => 44,
            _ => 45 - row,
        };
        site(&b, pad, 5, row, 180)?;
    }
    let soic = wired(find(&items, "SOIC28 Socket")?, 1, 28, &saved)?;
    for row in 1..=14 {
        site(&soic, row, -2, row, 0)?;
        site(&soic, 29 - row, 7, row, 180)?;
    }
    let card = "Connector CompactFlash 50 Male";
    let interleaved = wired(find(&items, card)?, 1, 50, &saved)?;
    let split = wired(find(&items, &format!("{card} [alt]"))?, 1, 50, &saved)?;
    for row in 1..=25 {
        site(&interleaved, row, -2, 2 * row - 1, 0)?;
        site(&interleaved, row + 25, -2, 2 * row, 0)?;
        site(&split, row, -2, row, 0)?;
        site(&split, row + 25, 5, row, 180)?;
    }
    Ok(())
}

#[test]
fn single_unit_alternates_have_their_own_pad_sets() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("alternate.tsm");
    let items = library("Sockets")?;
    for (name, total) in [
        ("IDI_220056-000", 30),
        ("QFN8 Socket", 9),
        ("QFN32 Socket", 33),
        ("QFN56 Socket", 57),
        ("QFN88 Socket", 89),
        ("QFP208 Socket", 208),
        ("TSOP44 Socket", 44),
    ] {
        let item = find(&items, &format!("{name} [alt]"))?;
        let body = wired(item, 1, total, &saved)?;
        // Keep surviving endpoints. Additional contacts extend the two
        // columns in pairs, beginning with 51 and 52 on row 26.
        for pad in 1..=total {
            match pad {
                1..=25 => site(&body, pad, -2, pad, 0)?,
                26..=50 => site(&body, pad, 5, pad - 25, 180)?,
                _ if pad.is_multiple_of(2) => site(&body, pad, 5, pad / 2, 180)?,
                _ => site(&body, pad, -2, pad.div_ceil(2), 0)?,
            }
        }
    }
    Ok(())
}
