use super::cern::{check, find, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, Item};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry, Point};

const GRID: i32 = 1_270_000;

// The windings couple magnetically. Neither the series straps nor the
// parallel straps in the application drawings are internal connections.
fn views(item: &Item, unit: u16, count: usize, path: &Path) -> Result<[Drawing; 2], String> {
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    let (a, standard) = probe_groups(item, unit, 1, &[], path, &[])?;
    let (b, iec) = probe_groups(item, unit, 2, &[], path, &[])?;
    assert_eq!(a, b, "{} unit {unit}", item.name);
    assert_eq!(standard.pins, iec.pins);
    assert_eq!(iec.pins.len(), count, "{} unit {unit}", item.name);
    for pin in &iec.pins {
        assert_eq!(pin.unit, unit);
        assert_eq!(pin.shape, "line");
        assert!(!pin.hidden);
    }
    Ok([standard, iec])
}

fn contact(body: &Drawing, number: &str, label: &str, x: i32, y: i32) -> Result<(), String> {
    let role = if matches!(label, "NC" | "DNC") {
        "no_connect"
    } else {
        "passive"
    };
    check(body, number, label, role)?;
    let pin = body.terminal(number).ok_or("missing magnetic contact")?;
    assert_eq!(pin.position_nm, [x * GRID, y * GRID], "pad {number}");
    assert_eq!(pin.angle, if x <= 0 { 0 } else { 180 });
    Ok(())
}

// The filled marks, measured in micrometres, identify the start of each coil.
fn dots(body: &Drawing, expected: &[Point]) {
    let mut actual = Vec::new();
    for g in &body.artwork.graphics {
        if let Geometry::Circle { center, radius_nm } = g.geometry {
            assert_eq!(g.fill, Fill::Outline);
            assert!(radius_nm > 0);
            actual.push(center);
        }
    }
    actual.sort_unstable();
    let mut wanted: Vec<_> = expected
        .iter()
        .map(|&[x, y]| [x * 1000, y * 1000])
        .collect();
    wanted.sort_unstable();
    assert_eq!(actual, wanted, "{}", body.style_name);
}

// Verify a contiguous row or column of four IEC semicircles on the
// specified terminal pair, regardless of primitive order or direction.
fn winding(body: &Drawing, start: Point, step: Point) {
    if body.style != 2 {
        return;
    }
    for i in 0..4 {
        let a = [start[0] + i * step[0], start[1] + i * step[1]];
        let b = [a[0] + step[0], a[1] + step[1]];
        let crown = [step[1].abs(), step[0].abs()];
        assert!(
            body.artwork.graphics.iter().any(|g| {
                let Geometry::Arc { start, mid, end } = g.geometry else {
                    return false;
                };
                let rise = [
                    (2 * mid[0] - a[0] - b[0]).abs(),
                    (2 * mid[1] - a[1] - b[1]).abs(),
                ];
                rise == crown && ((start, end) == (a, b) || (start, end) == (b, a))
            }),
            "missing turn between {a:?} and {b:?}"
        );
    }
}

// Coilcraft document 613, page 1. Dotted terminal first in each pair.
const SIX_FILAR: [[&str; 2]; 6] = [
    ["4", "1"],
    ["5", "2"],
    ["6", "3"],
    ["10", "7"],
    ["11", "8"],
    ["12", "9"],
];
const BIFILAR: [[&str; 2]; 6] = [
    ["1", "12"],
    ["2", "11"],
    ["3", "10"],
    ["4", "9"],
    ["5", "8"],
    ["6", "7"],
];

fn hexa<'a>(items: &'a [Item], name: &str, units: u16) -> Result<&'a Item, String> {
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    assert_eq!(symbol.pins.len(), 12, "{name}");
    assert_eq!(symbol.pins.iter().map(|p| p.unit).max(), Some(units));
    Ok(item)
}

#[test]
fn hexa_path_units_and_alternates_keep_six_independent_windings() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    for (name, pairs) in [
        ("IND_COILCRAFT_HPH1-2", SIX_FILAR),
        ("IND_COILCRAFT_HPH1-2 [alt]", SIX_FILAR),
        ("IND_COILCRAFT_HPH3-6", BIFILAR),
        ("IND_COILCRAFT_HPH3-6 [alt]", BIFILAR),
    ] {
        let item = hexa(&items, name, 6)?;
        for (unit, [start, end]) in (1..=6).zip(pairs) {
            for body in views(item, unit, 2, &f.0.join("split.tsm"))? {
                contact(&body, start, start, 0, 0)?;
                contact(&body, end, end, 6, 0)?;
                dots(
                    &body,
                    if body.style == 1 {
                        &[[1270, 1778]]
                    } else {
                        &[[1905, 1905]]
                    },
                );
                winding(&body, [1_905_000, 0], [952_500, 0]);
            }
        }
    }
    Ok(())
}

fn grouped(body: &Drawing, pairs: &[[&str; 2]]) -> Result<(), String> {
    let mut marks = Vec::new();
    let (x, offset) = if body.style == 1 {
        (2540, 1270)
    } else {
        (1778, 889)
    };
    for (row, &[start, end]) in (1..).zip(pairs) {
        let y = -2 * row;
        contact(body, start, start, -4, y)?;
        contact(body, end, end, 12, y)?;
        marks.push([x, y * 1270 + offset]);
        winding(body, [2 * GRID, y * GRID], [GRID, 0]);
    }
    dots(body, &marks);
    Ok(())
}

#[test]
fn hexa_path_grouped_units_follow_the_supplier_winding_order() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let all = hexa(&items, "IND_COILCRAFT_HPH1-2_a", 1)?;
    let mut rows = SIX_FILAR;
    rows.reverse();
    for body in views(all, 1, 12, &f.0.join("six.tsm"))? {
        grouped(&body, &rows)?;
    }
    let paired = hexa(&items, "IND_COILCRAFT_HPH3-6_a", 3)?;
    for (unit, [upper, lower]) in [(1, [1, 0]), (2, [3, 2]), (3, [5, 4])] {
        for body in views(paired, unit, 4, &f.0.join("pair.tsm"))? {
            grouped(&body, &[BIFILAR[upper], BIFILAR[lower]])?;
        }
    }
    Ok(())
}

#[test]
fn mounting_and_unused_pads_remain_isolated_from_power_and_rf_paths() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    // The SER2012 mounting land touches the winding internally. It must
    // remain externally isolated without aliasing it to a guessed end.
    for (name, mounting) in [
        ("IND_COILCRAFT_SER1052", "NC"),
        ("IND_COILCRAFT_SER1390", "NC"),
        ("IND_COILCRAFT_SER2012", "DNC"),
    ] {
        for body in views(find(&items, name)?, 1, 3, &f.0.join("power.tsm"))? {
            contact(&body, "1", "1", -2, 0)?;
            contact(&body, "2", "2", 8, 0)?;
            contact(&body, "3", mounting, -2, -2)?;
            dots(&body, &[]);
            winding(&body, [GRID, 0], [GRID, 0]);
        }
    }
    let rf = find(&items, "IND_MINI-CIRCUITS_TCCH-80+")?;
    for body in views(rf, 1, 4, &f.0.join("bias.tsm"))? {
        contact(&body, "1", "RF-IN & DC", 0, 0)?;
        contact(&body, "3", "DC", 6, 0)?;
        contact(&body, "4", "NC", 0, -2)?;
        contact(&body, "2", "NC", 6, -2)?;
        dots(&body, &[]);
        winding(&body, [1_905_000, 0], [952_500, 0]);
    }
    Ok(())
}

#[test]
fn pulse_and_vertical_rb_start_at_the_two_upper_terminals() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    for (name, left, right) in [
        ("IND_PULSE_PF0553NL", ["1", "3"], ["2", "4"]),
        ("IND_SCHAFFNER_RB (1Phase)-", ["L1", "L1'"], ["L2", "L2'"]),
    ] {
        for body in views(find(&items, name)?, 1, 4, &f.0.join("vertical.tsm"))? {
            for (x, [start, end], coil) in [(-4, left, 2), (10, right, 4)] {
                contact(&body, start, start, x, -2)?;
                contact(&body, end, end, x, -6)?;
                winding(&body, [coil * GRID, -2 * GRID], [0, -GRID]);
            }
            if body.style == 1 {
                dots(&body, &[[3175, -2540], [4445, -2540]]);
            } else {
                dots(&body, &[[1270, -1270], [6350, -1270]]);
            }
        }
    }
    Ok(())
}

#[test]
fn rb_line_contacts_are_dotted_and_load_contacts_are_primed() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let item = find(&items, "IND_SCHAFFNER_RB (1Phase)")?;
    for body in views(item, 1, 4, &f.0.join("line.tsm"))? {
        for (start, end, y) in [("L1", "L1'", 3), ("L2", "L2'", 0)] {
            contact(&body, start, start, 0, y)?;
            contact(&body, end, end, 6, y)?;
            winding(&body, [1_905_000, y * GRID], [952_500, 0]);
        }
        dots(&body, &[[2350, 4500], [2350, -690]]);
    }
    Ok(())
}

#[test]
fn four_line_chokes_keep_all_eight_contacts_without_external_straps() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    for (name, rows, offsets) in [
        ("IND_LAIRD_CM5740Z241B-10", [-2, -4, -6, -8], [800; 4]),
        (
            "IND_WURTH_WE-SL_74420 4 windings",
            [-2, -4, -8, -10],
            [-800, -800, 800, 800],
        ),
    ] {
        for body in views(find(&items, name)?, 1, 8, &f.0.join("array.tsm"))? {
            let mut marks = Vec::new();
            for ((start, end), (row, offset)) in [("1", "8"), ("2", "7"), ("3", "6"), ("4", "5")]
                .into_iter()
                .zip(rows.into_iter().zip(offsets))
            {
                contact(&body, start, start, -4, row)?;
                contact(&body, end, end, 12, row)?;
                marks.push([1650, row * 1270 + offset]);
                winding(&body, [2 * GRID, row * GRID], [GRID, 0]);
            }
            dots(&body, &marks);
            // The Laird two-turn links are optional PCB traces.
            for g in &body.artwork.graphics {
                if let Geometry::Polyline { points } = &g.geometry {
                    assert!(
                        points
                            .windows(2)
                            .all(|p| p[0][0] == p[1][0] || p[0][1] == p[1][1])
                    );
                }
            }
        }
    }
    Ok(())
}
