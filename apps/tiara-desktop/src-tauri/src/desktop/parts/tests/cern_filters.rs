use super::cern::{check, find, library};
use super::wiring::probe_groups;
use super::{Fixture, Item};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry, Point};

const GRID: i32 = 1_270_000;

// Probe both saved drawings so a style-specific pin override cannot go unnoticed.
fn drawings(item: &Item, path: &Path, bonds: &[&[&str]]) -> Result<[Drawing; 2], String> {
    let (first, standard) = probe_groups(item, 1, 1, &[], path, bonds)?;
    let (next, iec) = probe_groups(item, 1, 2, &[], path, bonds)?;
    assert_eq!(first, next, "{}", item.name);
    assert_eq!(standard.style_name, "Standard");
    assert_eq!(iec.style_name, "IEC 60617");
    Ok([standard, iec])
}

// Signed columns and rows on the original CERN 50 mil schematic grid.
fn site(body: &Drawing, pad: &str, label: &str, x: i32, y: i32) -> Result<(), String> {
    let role = if label == "NC" {
        "no_connect"
    } else {
        "passive"
    };
    check(body, pad, label, role)?;
    let pin = body.terminal(pad).ok_or("missing filter contact")?;
    assert_eq!(pin.position_nm, [x * GRID, y * GRID], "pad {pad}");
    assert_eq!(pin.angle, if x < 0 { 0 } else { 180 }, "pad {pad}");
    assert_eq!(pin.shape, "line");
    assert!(!pin.hidden);
    Ok(())
}

#[test]
fn murata_bias_and_return_paths_are_separate_filter_elements() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    for model in ["FIL_MURATA_BNX002", "FIL_MURATA_BNX016", "FIL_MURATA_BNX02"] {
        let item = find(&items, model)?;
        for body in drawings(item, &f.0.join("bnx.tsm"), &[])? {
            // The three physical CG lands share pad number 4.
            assert_eq!(body.pins.len(), 4);
            site(&body, "1", "B", -4, -2)?;
            site(&body, "2", "CB", 18, -2)?;
            site(&body, "3", "PSG", -4, -6)?;
            site(&body, "4", "CG", 18, -6)?;
        }
    }
    Ok(())
}

#[test]
fn murata_rf_lands_and_four_channel_ground_bond_survive_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let lfl = find(&items, "FIL_MURATA_LFL21_TC")?;
    for body in drawings(lfl, &f.0.join("lfl.tsm"), &[])? {
        assert_eq!(body.pins.len(), 8);
        site(&body, "8", "IN", -4, -2)?;
        site(&body, "4", "OUT", 20, -2)?;
        for (x, nc, first, second) in [(-4, "2", "1", "3"), (20, "6", "7", "5")] {
            site(&body, nc, "NC", x, -6)?;
            site(&body, first, "GND", x, -8)?;
            site(&body, second, "GND", x, -10)?;
        }
    }

    // Only the two NFA grounds are internally common. Matching IO names
    // denote opposite ends of one channel, not a short across the filter.
    let nfa = find(&items, "FIL_MURATA_NFA21SL")?;
    for body in drawings(nfa, &f.0.join("nfa.tsm"), &[&["1", "2"]])? {
        assert_eq!(body.pins.len(), 10);
        site(&body, "1", "GND", -4, -18)?;
        site(&body, "2", "GND", 12, -18)?;
        for (left, right, channel, y) in [
            ("7", "3", "IO1", -14),
            ("8", "4", "IO2", -10),
            ("9", "5", "IO3", -6),
            ("10", "6", "IO4", -2),
        ] {
            site(&body, left, channel, -4, y)?;
            site(&body, right, channel, 12, y)?;
        }
    }
    Ok(())
}

#[test]
fn mains_filters_keep_unprimed_line_separate_from_load_and_earth() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    for (model, x) in [
        ("FIL_SCHAFFNER_FN 402", 16),
        ("FIL_SCHAFFNER_FN 406", 16),
        ("FIL_TYCO_FN405", 14),
    ] {
        let item = find(&items, model)?;
        for body in drawings(item, &f.0.join("fn.tsm"), &[])? {
            assert_eq!(body.pins.len(), 5);
            site(&body, "P", "P", -4, -2)?;
            site(&body, "N", "N", -4, -8)?;
            site(&body, "P'", "P'", x, -2)?;
            site(&body, "N'", "N'", x, -8)?;
            site(&body, "PE", "PE", x, -5)?;
        }
    }
    let item = find(&items, "FIL_SCHURTER_FPP-01(S1)")?;
    for body in drawings(item, &f.0.join("fpp.tsm"), &[])? {
        assert_eq!(body.pins.len(), 5);
        site(&body, "L", "L", -4, -2)?;
        site(&body, "N", "N", -4, -5)?;
        site(&body, "L'", "L'", 14, -2)?;
        site(&body, "N'", "N'", 14, -5)?;
        site(&body, "E", "E", 14, -8)?;
    }
    Ok(())
}

#[test]
fn coupled_windings_keep_four_distinct_sites_and_supplier_polarity() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    // Winding pairs are ordered from the dotted end. Eaton CTX and SDQ
    // number the second start 4, unlike DRQ, Bourns SRF and Coilcraft MSD.
    for (name, left, right) in [
        ("IND_BOURNS_SRF0703", ["1", "3"], ["2", "4"]),
        ("IND_BOURNS_SRF0703A", ["1", "3"], ["2", "4"]),
        ("IND_BOURNS_SRF1260A", ["1", "3"], ["2", "4"]),
        ("IND_COILCRAFT_MSD1278", ["1", "3"], ["2", "4"]),
        ("IND_COOPER_CTX", ["1", "2"], ["4", "3"]),
        ("IND_COOPER_DRQ", ["1", "3"], ["2", "4"]),
        ("IND_COOPER_SDQ", ["1", "2"], ["4", "3"]),
    ] {
        let item = find(&items, name)?;
        let wide = name == "IND_COILCRAFT_MSD1278";
        let (x1, x2) = if wide { (-4, 10) } else { (-2, 6) };
        for body in drawings(item, &f.0.join("coupled.tsm"), &[])? {
            assert_eq!(body.pins.len(), 4, "{name}");
            let axis = (x1 + x2) * GRID / 2;
            winding(&body, left, x1, axis)?;
            winding(&body, right, x2, axis)?;
            assert_eq!(
                body.artwork
                    .graphics
                    .iter()
                    .filter(|g| matches!(g.geometry, Geometry::Circle { .. }))
                    .count(),
                2,
                "{name}"
            );
        }
    }
    Ok(())
}

fn winding(body: &Drawing, [start, end]: [&str; 2], column: i32, axis: i32) -> Result<(), String> {
    site(body, start, start, column, -2)?;
    site(body, end, end, column, -6)?;
    let side = column.signum();
    let iec = body.style == 2;
    let short = !iec && axis == 3 * GRID;
    let turns = if short { 3 } else { 4 };
    let top = -2 * GRID - if short { GRID / 2 } else { 0 };
    let root = axis + side * if iec { GRID } else { 3 * GRID / 2 };
    let graphics = &body.artwork.graphics;

    // A filled dot above the first turn, on this winding's side of the core.
    let dot = [
        axis + side * if iec { 2 * GRID } else { GRID / 2 },
        top + if iec { GRID } else { GRID / 2 },
    ];
    let mark = Geometry::Circle {
        center: dot,
        radius_nm: GRID / 5,
    };
    assert!(
        graphics
            .iter()
            .any(|g| g.fill == Fill::Outline && g.geometry == mark),
        "missing dot at pad {start}"
    );

    // Each lead meets its own coil at the inner end of the actual pin.
    for (pad, y) in [(start, top), (end, top - turns * GRID)] {
        let pin = body.terminal(pad).ok_or("missing winding pin")?;
        let [x, row] = pin.position_nm;
        let tip = [x - side * pin.length_nm, row];
        assert!(
            graphics.iter().any(|g| match &g.geometry {
                Geometry::Polyline { points } => joins(points, tip, [root, y]),
                _ => false,
            }),
            "missing lead at pad {pad}"
        );
    }

    // Standard draws two cubic halves per turn. IEC draws one semicircle.
    for i in 0..turns {
        let y = top - i * GRID;
        let a = [root, y];
        let b = [root, y - GRID];
        let crest = [axis + side * GRID / 2, y - GRID / 2];
        if iec {
            assert!(
                graphics.iter().any(|g| match g.geometry {
                    Geometry::Arc { start, mid, end } => mid == crest && joins(&[start, end], a, b),
                    _ => false,
                }),
                "IEC turn {i} on {start}-{end}"
            );
        } else {
            for edge in [a, b] {
                assert!(
                    graphics.iter().any(|g| match &g.geometry {
                        Geometry::Bezier { points } => joins(points, edge, crest),
                        _ => false,
                    }),
                    "Standard turn {i} on {start}-{end}"
                );
            }
        }
    }
    Ok(())
}

fn joins(points: &[Point], a: Point, b: Point) -> bool {
    matches!(points, [from, .., to] if (*from, *to) == (a, b) || (*from, *to) == (b, a))
}
