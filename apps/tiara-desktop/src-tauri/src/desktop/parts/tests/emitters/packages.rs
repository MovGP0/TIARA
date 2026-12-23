use super::{Drawing, Fill, Geometry, check_cern_polarity};
use tiara_parts::drawing::Point;

fn check_pad(body: &Drawing, number: u16, role: &str, position: Point) {
    let pin = body
        .terminal(&number.to_string())
        .unwrap_or_else(|| panic!("missing pad {number}"));
    assert_eq!(pin.name, role);
    assert_eq!(pin.electrical, "passive");
    assert_eq!(pin.position_nm, position);
}

fn has_path(body: &Drawing, expected: &[Point]) -> bool {
    body.artwork
        .graphics
        .iter()
        .any(|g| matches!(&g.geometry, Geometry::Polyline { points } if points == expected))
}

fn check_blank(body: &Drawing) {
    let mut pads = Vec::new();
    for g in &body.artwork.graphics {
        match &g.geometry {
            Geometry::Text { .. } => {}
            Geometry::Circle { center, radius_nm } => {
                assert_eq!(g.fill, Fill::None);
                assert_eq!(center[1], 0);
                assert!(*radius_nm < center[0].abs());
                assert_eq!(center[0].abs() + radius_nm, 1_270_000);
                pads.push(center[0].signum());
            }
            _ => panic!("unexpected connection or emitter in blank position"),
        }
    }
    pads.sort_unstable();
    assert_eq!(pads, [-1, 1]);
}

fn check_avago(body: &Drawing) {
    check_pad(body, 1, "A", [-8_890_000, 0]);
    check_pad(body, 2, "C", [8_890_000, 0]);
    check_pad(body, 3, "A_HS", [-8_890_000, -2_540_000]);
    // The metal slug touches the anode rail, above the two opposing Zeners.
    assert!(has_path(
        body,
        &[[-5_080_000, -2_540_000], [-3_810_000, -2_540_000]]
    ));
    assert!(has_path(
        body,
        &[
            [-3_810_000, 0],
            [-3_810_000, -5_080_000],
            [3_810_000, -5_080_000],
            [3_810_000, 0]
        ]
    ));
    let mut tips = Vec::new();
    for g in &body.artwork.graphics {
        let Geometry::Polyline { points } = &g.geometry else {
            continue;
        };
        let &[a, b, tip, end] = points.as_slice() else {
            continue;
        };
        if g.fill != Fill::None || a != end {
            continue;
        }
        assert_eq!(a[0], b[0]);
        assert_eq!(a[1] + b[1], 2 * tip[1]);
        let mut bar = vec![[tip[0], b[1]], [tip[0], a[1]]];
        if tip[1] == -5_080_000 {
            assert!(a[0].abs() > tip[0].abs());
            bar.push([tip[0] - tip[0].signum() * 430_000, a[1]]);
        } else {
            assert!(a[0] < tip[0]);
        }
        assert!(has_path(body, &bar));
        tips.push(tip);
    }
    tips.sort_unstable();
    assert_eq!(
        tips,
        [
            [-640_000, -5_080_000],
            [640_000, -5_080_000],
            [1_000_000, 0]
        ]
    );
}

pub(super) fn check(name: &str, unit: u16, body: &Drawing) -> Option<usize> {
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    match name {
        "LED x3 BK-1A2C-BOT_G-3A4C_G-5A6C-TOP" | "LED x3 BK-1A2C-BOT_Y-3A4C_Y-5A6C-TOP" => {
            assert_eq!(body.pins.len(), 2);
            let blank = unit == 1;
            check_pad(
                body,
                unit * 2 - 1,
                if blank { "PAD1" } else { "A" },
                [-3_810_000, 0],
            );
            check_pad(
                body,
                unit * 2,
                if blank { "PAD2" } else { "C" },
                [3_810_000, 0],
            );
            if blank {
                assert_eq!(labels, ["BOT", "Blank"]);
                check_blank(body);
                return Some(0);
            }
            let color = if name.contains("_G-") {
                "Green"
            } else {
                "Yellow"
            };
            assert_eq!(labels, [if unit == 2 { "MID" } else { "TOP" }, color]);
        }
        "LED x6 Red" | "LED Green 1C 2A + Hidden Thermal Pad [alt]" => {
            assert_eq!(body.pins.len(), 2);
            check_pad(body, unit * 2, "A", [-3_810_000, 0]);
            check_pad(body, unit * 2 - 1, "C", [3_810_000, 0]);
            if name == "LED x6 Red" {
                assert_eq!(labels, [format!("D{unit}")]);
            }
        }
        "LED_AVAGO_ASMT-MYB9" => {
            check_avago(body);
            return Some(1);
        }
        "LED_LUMILEDS_L1CU" => {
            check_pad(body, 1, "C", [12_700_000, 0]);
            check_pad(body, 2, "TH", [12_700_000, -2_540_000]);
            check_pad(body, 3, "A", [-2_540_000, 0]);
            assert!(labels.contains(&"TH"));
            // Only the isolated thermal stub lies below the LED cathode.
            let stub = [[9_340_000, -2_540_000], [10_160_000, -2_540_000]];
            assert!(has_path(body, &stub));
            for g in &body.artwork.graphics {
                if let Geometry::Polyline { points } = &g.geometry {
                    assert!(points == &stub || points.iter().all(|p| p[1] > -2_540_000));
                }
            }
        }
        _ => return None,
    }
    Some(check_cern_polarity(name, body))
}
