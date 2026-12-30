use super::cern::{check, find, library};
use super::wiring::probe_groups;
use super::{Asset, Fixture, Item};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const GRID: i32 = 1_270_000;

// Each tuple identifies a physical pad, its function and coordinates in 50 mil steps.
// Windings and application-side jumpers must never merge distinct package nets.
type Site<'a> = (&'a str, &'a str, i32, i32);
fn verify(items: &[Item], file: &Path, model: &str, sites: &[Site<'_>]) -> Result<Drawing, String> {
    let name = format!("XFMR_MINI-CIRCUITS_{model}");
    let item = find(items, &name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name);
    };
    assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    let (a, standard) = probe_groups(item, 1, 1, &[], file, &[])?;
    let (b, iec) = probe_groups(item, 1, 2, &[], file, &[])?;
    assert_eq!(a, b, "{model}");
    assert_eq!(standard.pins, iec.pins, "{model}");
    assert_eq!(iec.pins.len(), sites.len(), "{model}");
    for &(number, label, x, y) in sites {
        let role = if matches!(label, "NC" | "NU") {
            "no_connect"
        } else {
            "passive"
        };
        check(&iec, number, label, role)?;
        let pin = iec.terminal(number).ok_or("missing RF terminal")?;
        assert_eq!(pin.position_nm, [x * GRID, y * GRID], "{model} {number}");
        assert_eq!(pin.angle, if x < 0 { 0 } else { 180 });
        assert_eq!(pin.shape, "line");
        assert!(!pin.hidden);
    }
    for body in [&standard, &iec] {
        let jumper =
            body.artwork.graphics.iter().any(
                |g| matches!(&g.geometry,Geometry::Text{label} if label.value=="LINK 1-2 ON PCB"),
            );
        assert_eq!(
            jumper,
            matches!(model, "TCM1-43X-4+" | "TCM2-43X"),
            "{model}"
        );
    }
    Ok(iec)
}

// Centres in micrometres. Junctions also use filled circles, so counting
// circles alone cannot verify which end carries the polarity mark.
fn marks(body: &Drawing, points: &[[i32; 2]]) {
    for &[x, y] in points {
        assert!(
            body.artwork.graphics.iter().any(|g| g.fill == Fill::Outline
                && matches!(g.geometry,Geometry::Circle{center,..} if center==[x*1000,y*1000])),
            "missing mark at ({x}, {y})"
        );
    }
}
#[test]
fn three_windings_and_w38_center_taps_follow_the_supplier_pin_table() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("transformer.tsm");
    let body = verify(
        &items,
        &file,
        "T-622-KK81+",
        &[
            ("1", "X_PR_DOT", -4, -2),
            ("6", "X_PR", 12, -2),
            ("2", "Y_PR_DOT", -4, -4),
            ("5", "Y_PR", 12, -4),
            ("3", "Z_PR_DOT", -4, -6),
            ("4", "Z_PR", 12, -6),
        ],
    )?;
    marks(&body, &[[1524, -1524], [1524, -4064], [1524, -6604]]);
    for (model, tap) in [("T1-6T+", "SCT"), ("T2-1T+", "SCT"), ("T4-6-KK81", "NC")] {
        let body = verify(
            &items,
            &file,
            model,
            &[
                ("4", "PDOT", -4, -2),
                ("5", "NC", -4, -4),
                ("6", "P", -4, -6),
                ("3", "SDOT", 12, -2),
                ("2", tap, 12, -4),
                ("1", "S", 12, -6),
            ],
        )?;
        marks(&body, &[[2540, -1270], [7620, -1270]]);
    }
    Ok(())
}
#[test]
fn a_secondary_tap_is_distinct_from_an_unused_land() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    for (model, second) in [
        ("TC1-1+", "NU"),
        ("TC1-42+", "NU"),
        ("TC1-1-13M+", "NC"),
        ("TC1-1-43X+", "NC"),
        ("TC2-1TX+", "SCT"),
        ("TC2-72T+", "SCT"),
        ("TC4-1TX", "SCT"),
        ("TCM2-1T", "SCT"),
    ] {
        let mut sites = vec![
            ("6", "PDOT", -4, -2),
            ("4", "P", -4, -6),
            ("1", "SDOT", 12, -2),
            ("2", second, 12, -4),
            ("3", "S", 12, -6),
        ];
        if model == "TCM2-1T" {
            sites.push(("5", "NU", -4, -4));
        }
        let body = verify(&items, &f.0.join("secondary.tsm"), model, &sites)?;
        let poles = match model {
            "TC1-1-13M+" | "TC1-1-43X+" => [[1524, -1524], [8636, -1524]],
            "TC1-1+" | "TC4-1TX" => [[2540, -1270], [7620, -1270]],
            _ => [[2540, -3429], [7620, -3429]],
        };
        marks(&body, &poles);
    }
    Ok(())
}
#[test]
fn config_h_has_a_dotted_secondary_on_pad_three() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("tap.tsm");
    let a = verify(
        &items,
        &file,
        "TC4-19G2",
        &[
            ("6", "PDOT", -4, -2),
            ("4", "P", -4, -10),
            ("3", "SDOT", 16, -2),
            ("2", "SCT", 16, -6),
            ("1", "S", 16, -10),
        ],
    )?;
    marks(&a, &[[4191, -1651], [11049, -1651], [11430, -7620]]);
    let b = verify(
        &items,
        &file,
        "TCM4-19",
        &[
            ("6", "PRI_DOT", -4, -2),
            ("4", "PRI", -4, -10),
            ("5", "NC", -4, -6),
            ("3", "SEC_DOT", 16, -2),
            ("2", "SEC_CT", 16, -6),
            ("1", "SEC", 16, -10),
        ],
    )?;
    marks(&b, &[[4826, -1780], [10414, -1780], [11430, -7620]]);
    Ok(())
}
#[test]
fn matching_transformers_distinguish_tapped_primary_and_common_return() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("matching.tsm");
    for (model, poles) in [
        ("TRS1.5-182+", [[2413, -5969], [13081, -1524]]),
        ("TRS1-182-75", [[2159, -1524], [13081, -1524]]),
    ] {
        let body = verify(
            &items,
            &file,
            model,
            &[
                ("4", "PDOT", -4, -2),
                ("1", "P", -4, -10),
                ("2", "SDOT", 16, -2),
                ("3", "S", 16, -10),
            ],
        )?;
        marks(&body, &poles);
    }
    let body = verify(
        &items,
        &file,
        "TRS2-252",
        &[
            ("1", "PDOT", -4, -2),
            ("2", "COMMON", -4, -8),
            ("3", "SDOT", 12, -2),
            ("4", "NU", 12, -6),
            ("5", "NU", 12, -8),
            ("6", "NU", 12, -10),
        ],
    )?;
    marks(&body, &[[2540, -3429], [7620, -3429], [2540, -10160]]);
    Ok(())
}
#[test]
fn wideband_baluns_keep_their_own_ground_and_output_pads() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let file = f.0.join("balun.tsm");
    for (model, one, two, hot, unused) in [
        ("TCM1-43X-4+", "PRI_GND1", "PRI_GND2", "6", "5"),
        ("TCM2-43X", "PRI_GND1", "PRI_GND2", "6", "5"),
        ("TCM1-63AX+", "NC", "PRI_GND", "6", "5"),
        ("TCM1-83X", "NC", "PRI_GND", "5", "6"),
    ] {
        let body = verify(
            &items,
            &file,
            model,
            &[
                ("3", "PRI_DOT", -4, -2),
                ("1", one, -4, -6),
                ("2", two, -4, -10),
                (hot, "SEC_DOT", 16, -2),
                (unused, "NC", 16, -6),
                ("4", "SEC", 16, -10),
            ],
        )?;
        marks(&body, &[[2159, -1524], [13081, -1524]]);
    }
    let a = verify(
        &items,
        &file,
        "TCM2-33WX+",
        &[
            ("6", "PRI_DOT", -4, -8),
            ("2", "PRI_GND", -4, -13),
            ("5", "GND", -4, -15),
            ("4", "SEC_DOT", 16, -2),
            ("1", "NC", 16, -8),
            ("3", "SEC", 16, -15),
        ],
    )?;
    marks(&a, &[[4550, -9440], [10922, -1651]]);
    let b = verify(
        &items,
        &file,
        "TCM2-672X+",
        &[
            ("3", "PRI_DOT", -4, -2),
            ("2", "PRI_GND", -4, -6),
            ("1", "NC", -4, -9),
            ("4", "SEC_DOT", 16, -2),
            ("5", "SEC", 16, -6),
            ("6", "NC", 16, -9),
        ],
    )?;
    marks(&b, &[[2159, -1524], [13081, -1524]]);
    Ok(())
}
