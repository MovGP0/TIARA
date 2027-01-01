use super::cern::{check, find, labels, library};
use super::wiring::probe_unit;
use super::{Asset, Fixture, Item};
use tiara_parts::drawing::{Drawing, Geometry};

fn drawings(item: &Item, unit: u16) -> Result<[Drawing; 2], String> {
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(item.name.clone());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    assert!(symbol.on_board && symbol.include_in_bom && symbol.exclude_from_sim);
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("trenz.tsm");
    let (a, standard) = probe_unit(item, unit, 1, &[], &saved)?;
    let (b, iec) = probe_unit(item, unit, 2, &[], &saved)?;
    assert_eq!(a, b);
    assert_eq!(standard.pins, iec.pins);
    Ok([standard, iec])
}

fn contact(body: &Drawing, number: i32, even_left: bool) -> Result<&str, String> {
    let left = (number % 2 == 0) == even_left;
    let y = -9_500_000 - ((number - 1) / 2) * 2_540_000;
    let at = |x| {
        body.artwork
            .graphics
            .iter()
            .find_map(|g| match &g.geometry {
                Geometry::Text { label } if label.at == [x, y] => Some(label.value.as_str()),
                _ => None,
            })
    };
    let text = number.to_string();
    assert_eq!(
        at(if left { 18_000_000 } else { 32_000_000 }),
        Some(text.as_str())
    );
    at(if left { 8_200_000 } else { 41_800_000 }).ok_or(text)
}

#[test]
fn trenz_contact_guides_keep_headers_and_polarity_in_both_orientations() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, titles) in [
        ("PCBM_TRENZ_TE0712", &["JM1", "JM2", "JM3"][..]),
        ("PCBM_TRENZ_TE0714", &["JM1", "JM2"][..]),
        ("PCBM_TRENZ_TE0714 [alt]", &["JM1", "JM2"][..]),
        ("PCBM_TRENZ_TE0741", &["JB1", "JB2", "JB3"][..]),
    ] {
        let item = find(&items, name)?;
        let mirrored = name.ends_with("[alt]");
        for (unit, title) in (1..).zip(titles) {
            for body in drawings(item, unit)? {
                assert!(body.pins.is_empty());
                let text = labels(&body);
                assert!(text.contains(title));
                assert_eq!(text.iter().filter(|&&s| s == "Shield").count(), 2);
                for number in 1..=if unit == 3 { 60 } else { 100 } {
                    assert!(!contact(&body, number, mirrored)?.is_empty());
                }
                if name.contains("0714") && unit == 2 {
                    assert_eq!(contact(&body, 13, mirrored)?, "B15_L1_N");
                    assert_eq!(contact(&body, 15, mirrored)?, "B15_L1_P");
                    assert_eq!(contact(&body, 67, mirrored)?, "SPI-DQO");
                }
                if name.contains("0741") {
                    let nc = match unit {
                        1 => &[8, 40][..],
                        2 => &[20][..],
                        _ => &[56][..],
                    };
                    for &number in nc {
                        assert_eq!(contact(&body, number, false)?, "NC");
                    }
                    if unit == 1 {
                        assert_eq!(contact(&body, 27, false)?, "EN1");
                    }
                    assert!(!text.iter().any(|s| s.starts_with("NetJM")));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn trenz_mounting_units_retain_passive_sites_and_generic_guide_has_none() -> Result<(), String> {
    let items = library("PCB Modules")?;
    for (name, unit, count) in [
        ("PCBM_TRENZ_TE0712", 4, 4),
        ("PCBM_TRENZ_TE0714", 3, 2),
        ("PCBM_TRENZ_TE0714 [alt]", 3, 2),
    ] {
        for body in drawings(find(&items, name)?, unit)? {
            assert_eq!(body.pins.len(), count);
            for (index, y) in (1..)
                .zip([-2_540_000, -5_080_000, -7_620_000, -10_160_000])
                .take(count)
            {
                let id = format!("MEC{index}");
                check(&body, &id, &format!("Mec{index}"), "passive")?;
                let pin = body.terminal(&id).ok_or(id)?;
                assert_eq!(pin.position_nm, [-5_080_000, y]);
                assert_eq!(pin.shape, "line");
            }
        }
    }
    let views = drawings(find(&items, "PCBM_TRENZ_TE0807")?, 1)?;
    for body in &views {
        assert!(body.pins.is_empty());
        assert!(labels(body).contains(&"TE0807 GENERIC"));
        assert_eq!(
            body.artwork
                .graphics
                .iter()
                .filter(|g| matches!(g.geometry, Geometry::Circle { .. }))
                .count(),
            4
        );
    }
    assert!(labels(&views[1]).contains(&"FPGA"));
    Ok(())
}
