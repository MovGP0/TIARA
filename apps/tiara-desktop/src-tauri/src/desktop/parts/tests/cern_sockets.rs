use super::Fixture;
use super::cern::{check, find, library};
use super::wiring::{probe_unit, verify_wired_styles};
use tiara_parts::drawing::{Drawing, Geometry};

fn contacts(drawing: &Drawing) -> usize {
    // One semicircle per terminal. Ignore corner fillets and the DIP key.
    drawing
        .artwork
        .graphics
        .iter()
        .filter(|g| {
            matches!(&g.geometry,
                Geometry::Arc{start,mid,end} if (start[0]==end[0] && start[0]!=mid[0])
                || (start[1]==end[1] && start[1]!=mid[1] && start[0].abs_diff(end[0])==1_524_000)
            )
        })
        .count()
}

#[test]
fn round_socket_keys_and_heater_leads_stay_independent() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("round.tsm");
    let items = library("Sockets")?;
    let circular = find(&items, "TYCO_1415044-1")?;
    let super::Asset::Symbol(face) = &circular.asset else {
        return Err(circular.name.clone());
    };
    assert_eq!(face.field("Value"), "*");
    assert!(face.pins.iter().all(|pin| pin.unit > 1));
    let holes = face
        .artwork
        .graphics
        .iter()
        .filter(|g| g.unit == 1 && g.style == 2 && matches!(&g.geometry, Geometry::Circle { .. }))
        .count();
    assert_eq!(holes, 13);
    for terminal in 1_u16..=11 {
        let body = verify_wired_styles(circular, terminal + 1, &path)?;
        assert_eq!(body.pins.len(), 1);
        assert_eq!(contacts(&body), 1);
        assert_eq!(body.pins[0].angle, 180);
        let number = terminal.to_string();
        check(&body, &number, &number, "passive")?;
    }
    let tube = verify_wired_styles(find(&items, "DONGXIN_GZC9-Y(E88CC)")?, 1, &path)?;
    assert_eq!(tube.pins.len(), 9);
    assert_eq!(contacts(&tube), 9);
    for (n, name) in (1..).zip(["a'", "g'", "k'", "f", "f", "a", "g", "k", "SHIELD"]) {
        check(&tube, &n.to_string(), name, "passive")?;
    }
    Ok(())
}

#[test]
fn dual_and_single_inline_sockets_preserve_numbering_across_units() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("rows.tsm");
    let items = library("Sockets")?;
    for (family, sizes) in [
        (
            "DIPS",
            &[4, 6, 8, 10, 14, 16, 18, 20, 24, 28, 32, 40, 44, 48, 56][..],
        ),
        ("SIPS", &[4, 9, 20][..]),
    ] {
        for &count in sizes {
            let name = format!("{family}{count}");
            let item = find(&items, &name)?;
            let body = if matches!(name.as_str(), "DIPS8" | "DIPS44" | "DIPS56") {
                let (base, _) = probe_unit(item, 1, 1, &[], &path)?;
                let (female, socket) = probe_unit(item, 1, 2, &[], &path)?;
                let (male, adapter) = probe_unit(item, 1, 3, &[], &path)?;
                assert_eq!(base, female);
                assert_eq!(base, male);
                assert_eq!(socket.style_name, "IEC 60617 socket");
                assert_eq!(adapter.style_name, "IEC 60617 pin");
                assert_eq!(contacts(&adapter), 0);
                assert_eq!(
                    adapter
                        .artwork
                        .graphics
                        .iter()
                        .filter(|g| matches!(g.geometry, Geometry::Rectangle { .. }))
                        .count(),
                    usize::from(count)
                );
                socket
            } else {
                verify_wired_styles(item, 1, &path)?
            };
            check_range(&body, 1, count, count)?;
            if name == "DIPS4" {
                let super::Asset::Symbol(symbol) = &item.asset else {
                    return Err(name);
                };
                assert_eq!(symbol.field("Description"), "DIL Socket 4 Leads");
            }
        }
    }
    for suffix in ["+C", "_b"] {
        let item = find(&items, &format!("DIPS14{suffix}"))?;
        let body = verify_wired_styles(item, 1, &path)?;
        check_range(&body, 1, 14, 14)?;
    }
    for (unit, first) in [(1, 1), (2, 8)] {
        let body = verify_wired_styles(find(&items, "DIPS14_a")?, unit, &path)?;
        check_range(&body, first, 7, 14)?;
    }
    Ok(())
}

fn check_range(body: &Drawing, first: u16, count: u16, total: u16) -> Result<(), String> {
    assert_eq!(body.pins.len(), usize::from(count));
    assert_eq!(contacts(body), usize::from(count));
    for pin in first..first + count {
        let number = ((pin - 1) % total + 1).to_string();
        check(body, &number, &number, "passive")?;
    }
    Ok(())
}

#[test]
fn plcc_socket_units_retain_the_original_pad_groups() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let path = fixture.0.join("plcc.tsm");
    let items = library("Sockets")?;
    for total in [20, 28, 44, 84] {
        let name = format!("PLCCS{total}");
        let body = verify_wired_styles(find(&items, &name)?, 1, &path)?;
        check_range(&body, 1, total, total)?;
        if total != 20 {
            let split = find(&items, &format!("{name}_a"))?;
            // Only the 28-position variant starts its first unit on the top edge.
            let first = if total == 28 { 26 } else { 1 };
            let count = total / 4;
            for unit in 1..=4 {
                let section = verify_wired_styles(split, unit, &path)?;
                check_range(&section, first + (unit - 1) * count, count, total)?;
            }
        }
    }
    Ok(())
}
