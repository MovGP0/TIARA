use super::{Fixture, cern::find, files, wiring::verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const PITCH: i32 = 2_540_000;
const PIN_X: i32 = 5_080_000;
const LENGTH: i32 = 3_810_000;
const RADIUS: i32 = 889_000;
const BLOCK_WIDTH: i32 = 889_000;
const BLOCK_HEIGHT: i32 = 381_000;

fn wire(body: &Drawing, segment: &[[i32; 2]]) -> bool {
    body.artwork.graphics.iter().any(
        |g| matches!(&g.geometry, Geometry::Polyline { points } if points.as_slice() == segment || points.iter().rev().eq(segment)),
    )
}

fn terminals(body: &Drawing, rows: &[i32], x: i32, angle: i32, name: &str) {
    assert_eq!(body.pins.len(), rows.len(), "{name}");
    // One wire and one contact per pad, plus a shared mechanical mark.
    assert_eq!(
        body.artwork.graphics.len(),
        2 * rows.len() + usize::from(rows.len() > 1),
        "{name}"
    );
    assert!(body.supplies.is_empty() && body.bonds.is_empty(), "{name}");
    assert!(body.package.is_none(), "{name}");
    for (k, (pin, &y)) in body.pins.iter().zip(rows).enumerate() {
        assert_eq!(pin.number, (k + 1).to_string(), "{name}");
        assert_eq!(pin.name, format!("Pin_{}", k + 1), "{name}");
        assert_eq!(pin.position_nm, [x, y], "{name} pin {}", pin.number);
        assert_eq!(i32::from(pin.angle), angle, "{name} pin {}", pin.number);
        assert_eq!(pin.length_nm, LENGTH, "{name} pin {}", pin.number);
        assert_eq!(pin.electrical, "passive", "{name} pin {}", pin.number);
    }
}

fn male(body: &Drawing, rows: &[i32], name: &str) {
    let bars: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline)
        .filter_map(|g| match &g.geometry {
            Geometry::Rectangle { start, end } => Some((*start, *end)),
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), rows.len(), "{name}");
    for &y in rows {
        let held = bars.iter().any(|(s, e)| {
            s[0].min(e[0]) == 0
                && s[0].max(e[0]) == BLOCK_WIDTH
                && s[1].min(e[1]) == y - BLOCK_HEIGHT / 2
                && s[1].max(e[1]) == y + BLOCK_HEIGHT / 2
        });
        assert!(held, "{name} contact at {y}");
        assert!(
            wire(body, &[[PIN_X - LENGTH, y], [BLOCK_WIDTH, y]]),
            "{name} wire at {y}"
        );
    }
}

fn socket(body: &Drawing, rows: &[i32], name: &str) {
    let mid_x = if rows.len() == 1 {
        -RADIUS
    } else {
        PIN_X - LENGTH - RADIUS
    };
    let arcs: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Arc { start, mid, end }
                if g.fill == Fill::None && g.stroke.width_nm == 254_000 =>
            {
                Some((*start, *mid, *end))
            }
            _ => None,
        })
        .collect();
    assert_eq!(arcs.len(), rows.len(), "{name}");
    for &y in rows {
        let open_right = arcs.iter().any(|(s, m, e)| {
            *m == [mid_x, y]
                && s[0] == mid_x + RADIUS
                && e[0] == s[0]
                && s[1].min(e[1]) == y - RADIUS
                && s[1].max(e[1]) == y + RADIUS
        });
        assert!(open_right, "{name} arc at {y}");
        assert!(
            wire(body, &[[LENGTH - PIN_X, y], [mid_x, y]]),
            "{name} wire at {y}"
        );
    }
}

fn check_coupling(body: &Drawing, rows: &[i32], name: &str, is_pin: bool) {
    let dashes: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter(|g| g.stroke.pattern == "dash")
        .map(|g| &g.geometry)
        .collect();
    if let [first, .., last] = rows {
        // IEC 03-03-07 couples male blocks and the leads behind the female arcs.
        let x = if is_pin { BLOCK_WIDTH / 2 } else { -1_079_500 };
        assert!(
            matches!(dashes.as_slice(), [Geometry::Polyline { points }] if
            points.as_slice() == [[x, *first], [x, *last]] ||
            points.as_slice() == [[x, *last], [x, *first]]),
            "{name}"
        );
    } else {
        assert!(dashes.is_empty(), "{name}");
    }
}

#[test]
fn single_row_contacts_keep_pitch_and_artwork() -> Result<(), String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Connector.kicad_sym");
    let items = files::load(&file, None)?;
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("contacts.tsm");
    for n in 1..=60 {
        let rows: Vec<i32> = (0..n).map(|k| ((n - 1) / 2 - k) * PITCH).collect();
        for (suffix, x, angle) in [("Pin", PIN_X, 180), ("Socket", -PIN_X, 0)] {
            let name = format!("Conn_01x{n:02}_{suffix}");
            let body = verify_wired_styles(find(&items, &name)?, 1, &saved)?;
            terminals(&body, &rows, x, angle, &name);
            let is_pin = suffix == "Pin";
            check_coupling(&body, &rows, &name, is_pin);
            if is_pin {
                male(&body, &rows, &name);
            } else {
                socket(&body, &rows, &name);
            }
        }
    }
    Ok(())
}
