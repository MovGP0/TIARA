use super::Fixture;
use super::cern::{check, find, library};
use super::cern_windings::{marks, winding};
use super::wiring::probe_groups;
use tiara_parts::drawing::Geometry;

#[test]
fn gate_pulse_and_filter_starts_follow_their_own_pin_numbers() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let saved = f.0.join("pulse.tsm");
    for name in ["XFMR_SIRIO_TI 112", "XFMR_SIRIO_TI 113"] {
        let (standard, iec) = winding(
            &items,
            &saved,
            name,
            &[
                ("6", "PDOT", -4, -2),
                ("1", "P", -4, -6),
                ("3", "SDOT", 12, -2),
                ("4", "S", 12, -6),
            ],
        )?;
        marks(&standard, &[[2667, -3302], [7493, -3302]]);
        marks(&iec, &[[2540, -1651], [7620, -1651]]);
        check_coils(&iec, 5_080_000);
    }
    let (standard, iec) = winding(
        &items,
        &saved,
        "XFMR_TRACO_TCK-138",
        &[
            ("1", "1", -4, -2),
            ("4", "4", -4, -6),
            ("2", "2", 10, -2),
            ("3", "3", 10, -6),
        ],
    )?;
    marks(&standard, &[[3175, -2540], [4445, -2540]]);
    marks(&iec, &[[1016, -1651], [6604, -1651]]);
    check_coils(&iec, 3_810_000);
    Ok(())
}

fn check_coils(body: &tiara_parts::drawing::Drawing, x: i32) {
    let art = &body.artwork.graphics;
    assert_eq!(
        art.iter()
            .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
            .count(),
        8
    );
    assert!(art.iter().any(|g| matches!(&g.geometry, Geometry::Polyline{points} if points.as_slice()==[[x,-2_540_000],[x,-7_620_000]])));
}

#[test]
fn passive_delay_line_bonds_only_the_two_return_leads() -> Result<(), String> {
    let f = Fixture::new()?;
    let items = library("Inductors & Transformers")?;
    let item = find(&items, "DL_DATA-DELAY-DEVICES_1513")?;
    let saved = f.0.join("delay.tsm");
    let returns: &[&[&str]] = &[&["1", "7"]];
    let (a, standard) = probe_groups(item, 1, 1, &[], &saved, returns)?;
    let (b, iec) = probe_groups(item, 1, 2, &[], &saved, returns)?;
    assert_eq!(a, b);
    assert_eq!(standard.pins, iec.pins);
    assert_eq!(iec.pins.len(), 4);
    for (number, label, x, y) in [
        ("1", "GND", -4, -4),
        ("2", "IN", -4, -2),
        ("6", "OUT", 32, -2),
        ("7", "GND", 32, -4),
    ] {
        check(&iec, number, label, "passive")?;
        let pin = iec.terminal(number).ok_or("missing delay line pin")?;
        assert_eq!(pin.position_nm, [x * 1_270_000, y * 1_270_000]);
        assert_eq!(pin.shape, "line");
        assert_eq!(pin.angle, if x < 0 { 0 } else { 180 });
    }
    let art = &iec.artwork.graphics;
    assert_eq!(art.len(), 10);
    for segment in [
        [[0, -5_080_000], [35_560_000, -5_080_000]],
        [[0, -2_540_000], [15_748_000, -2_540_000]],
        [[35_560_000, -2_540_000], [19_812_000, -2_540_000]],
        [[16_256_000, -1_524_000], [19_304_000, -1_524_000]],
        [[17_780_000, -1_930_400], [17_780_000, -3_556_000]],
    ] {
        assert!(art.iter().any(
            |g| matches!(&g.geometry,Geometry::Polyline{points} if points.as_slice()==segment)
        ));
    }
    Ok(())
}
