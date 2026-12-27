use super::{Asset, Fixture, Item, cern::find, files, wiring::verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

const PITCH: i32 = 2_540_000;

fn switches() -> Result<Vec<Item>, String> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Switch.kicad_sym");
    files::load(&path, None)
}

fn pad(body: &Drawing, number: i32, x: i32, y: i32) -> Result<(), String> {
    let id = number.to_string();
    let pin = body
        .pins
        .iter()
        .find(|p| p.number == id)
        .ok_or_else(|| format!("Missing pad {id}"))?;
    assert_eq!(pin.position_nm, [x * PITCH, y * PITCH], "{id}");
    assert_eq!(pin.electrical, "passive");
    assert_eq!(pin.angle, if x < 0 { 0 } else { 180 });
    assert_eq!(pin.length_nm, (x.abs() - 1) * PITCH);
    Ok(())
}

fn line(body: &Drawing, expected: &[[i32; 2]]) -> bool {
    body.artwork.graphics.iter().any(
        |g| matches!(&g.geometry, Geometry::Polyline { points } if points.as_slice() == expected),
    )
}

#[test]
fn dip_switches_keep_independent_opposing_contacts_after_reload() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("dip.tsm");
    let items = switches()?;
    for count in 1..=12 {
        let item = find(&items, &format!("SW_DIP_x{count:02}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(item.name.clone());
        };
        assert_eq!(
            symbol.field("ki_fp_filters"),
            format!("SW?DIP?SPSTx{count:02}?*?P1.27mm* SW?DIP?SPSTx{count:02}?*?P2.54mm*")
        );
        let body = verify_wired_styles(item, 1, &saved)?;
        assert_eq!(i32::try_from(body.pins.len()), Ok(2 * count));
        for row in 0..count {
            let y = count / 2 - row;
            pad(&body, 1 + row, -3, y)?;
            pad(&body, 2 * count - row, 3, y)?;
            let baseline = y * PITCH;
            assert!(line(
                &body,
                &[
                    [-PITCH, baseline],
                    [-PITCH / 2, baseline],
                    [1_524_000, baseline + 1_524_000]
                ]
            ));
            assert!(line(&body, &[[PITCH / 2, baseline], [PITCH, baseline]]));
        }
    }
    Ok(())
}

#[test]
fn switch_banks_keep_their_poles_and_throws_in_both_styles() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("switch.tsm");
    let items = switches()?;
    for (name, unit, common, top, bottom) in [
        ("SW_SPDT", 1, 2, 1, 3),
        ("SW_SPDT_321", 1, 2, 3, 1),
        ("SW_Nidec_CAS-120A1", 1, 2, 3, 1),
        ("SW_SPDT_201", 1, 0, 2, 1),
        ("SW_SPDT_312", 1, 1, 3, 2),
        ("SW_Wuerth_450301014042", 1, 1, 3, 2),
        ("SW_DPDT_x2", 1, 2, 1, 3),
        ("SW_DPDT_x2", 2, 5, 4, 6),
        ("SW_SPDT_MSM", 1, 2, 1, 3),
        ("SW_SP3T", 1, 3, 1, 4),
        ("SW_DP3T", 1, 3, 1, 4),
        ("SW_DP3T", 2, 7, 5, 8),
    ] {
        let item = find(&items, name)?;
        let body = verify_wired_styles(item, unit, &saved)?;
        pad(&body, common, -2, 0)?;
        pad(&body, top, 2, 1)?;
        pad(&body, bottom, 2, -1)?;
        if name.ends_with("3T") {
            assert_eq!(body.pins.len(), 4);
            pad(&body, common - 1, 2, 0)?;
        } else {
            assert_eq!(body.pins.len(), 3);
        }
        if name == "SW_SPDT_MSM" {
            assert!(body.pins.iter().all(|p| p.name == p.number));
            assert!(line(&body, &[[-762_000, 0], [1_524_000, 0]]));
        }
    }
    for (name, unit, first) in [
        ("SW_SPST", 1, 1),
        ("SW_DPST_x2", 1, 1),
        ("SW_DPST_x2", 2, 3),
    ] {
        let body = verify_wired_styles(find(&items, name)?, unit, &saved)?;
        assert_eq!(body.pins.len(), 2);
        pad(&body, first, -2, 0)?;
        pad(&body, first + 1, 2, 0)?;
    }
    let bank = verify_wired_styles(find(&items, "SW_DPST")?, 1, &saved)?;
    assert_eq!(bank.pins.len(), 4);
    for (first, y) in [(1, -1), (3, 1)] {
        pad(&bank, first, -2, y)?;
        pad(&bank, first + 1, 2, y)?;
    }
    Ok(())
}
