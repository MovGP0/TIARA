use super::super::{Fixture, cern::find, files, wiring::verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

fn check_markers(body: &Drawing, count: usize, socket: bool) {
    let graphics = &body.artwork.graphics;
    let arcs = graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
        .count();
    let bars = graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline && matches!(g.geometry, Geometry::Rectangle { .. }))
        .count();
    assert_eq!((arcs, bars), if socket { (count, 0) } else { (0, count) });
    assert_eq!(
        graphics
            .iter()
            .filter(|g| matches!(g.geometry, Geometry::Circle { .. }))
            .count(),
        count
    );
}

fn check_contact(body: &Drawing, y: i32, hd: bool, right: bool, socket: bool) {
    let sign = if right { -1 } else { 1 };
    let tip = sign * if hd { -2_540_000 } else { -3_810_000 };
    let contact = tip + sign * if hd { 220_000 } else { 830_000 };
    let graphics = &body.artwork.graphics;
    assert!(graphics.iter().any(
        |g| matches!(&g.geometry,Geometry::Polyline{points} if points==&[[tip,y],[contact,y]])
    ));
    assert!(
        graphics.iter().any(|g| match &g.geometry {
            Geometry::Arc { mid, start, end } if socket =>
                *mid == [contact, y]
                    && (start[0] - contact) * sign > 0
                    && start[0] == end[0]
                    && start[1] != end[1]
                    && start[1] + end[1] == 2 * y,
            Geometry::Rectangle { start, end } if !socket =>
                g.fill == Fill::Outline
                    && start[0] == contact
                    && (end[0] - contact) * sign > 0
                    && start[1] != end[1]
                    && start[1] + end[1] == 2 * y,
            _ => false,
        }),
        "contact at {contact}, {y}"
    );
}

fn check_shell(body: &Drawing, shield_y: i32, mounting: bool, hd: bool) -> Result<(), String> {
    let graphics = &body.artwork.graphics;
    let shell = graphics
        .iter()
        .find_map(|g| match &g.geometry {
            Geometry::Polyline { points } if points.len() == 5 => Some(points),
            _ => None,
        })
        .ok_or("missing D shell")?;
    assert_eq!(shell[0], shell[4]);
    assert!(shell[0][0] < shell[1][0]);
    assert_eq!(shell[0][0], shell[3][0]);
    assert_eq!(shell[1][0], shell[2][0]);
    assert!(shell[0][1] > shell[1][1] && shell[3][1] < shell[2][1]);
    let shield = body.terminal("SH");
    assert_eq!(shield.is_some(), mounting);
    if let Some(pin) = shield {
        assert_eq!(pin.position_nm, [0, shield_y]);
        assert_eq!(pin.name, if hd { "" } else { "PAD" });
        assert_eq!(pin.angle, 90);
        assert_eq!(pin.length_nm, 3_810_000);
        let [left, low] = shell[3];
        let [right, high] = shell[2];
        let rise = i64::from(high - low) * i64::from(-left) / i64::from(right - left);
        let intersection = low + i32::try_from(rise).map_err(|e| e.to_string())?;
        assert!(graphics.iter().any(|g|matches!(&g.geometry, Geometry::Polyline {points} if points.len()==2 && points[0]==[0,shield_y+pin.length_nm] && points[1][0]==0 && points[1][1].abs_diff(intersection)<=10)));
    }
    Ok(())
}

// Look into the mating face, with the longer edge to the left.
// Grid offsets are in 2.54 mm steps. The HD centre row is staggered.
fn check_face(body: &Drawing, rows: &[i32], socket: bool) -> Result<(), String> {
    let hd = rows.len() == 3;
    let mut pad = 0;
    for (row, &width) in rows.iter().enumerate() {
        let x = if hd {
            [-959_400, 0, 959_400][row]
        } else {
            [150_000, 3_350_000][row]
        };
        for index in 0..width {
            pad += 1;
            let number = pad.to_string();
            let pin = body
                .terminal(&number)
                .ok_or_else(|| format!("lost pad {number}"))?;
            let step = 2 * index + 1 - width;
            let offset = i32::from(hd && row != 1);
            let grid = if socket {
                i32::from(hd) - step - offset
            } else {
                step + offset
            };
            let right = hd && row == 2;
            assert_eq!(
                pin.position_nm,
                [if right { 7_620_000 } else { -7_620_000 }, grid * 2_540_000]
            );
            assert_eq!(pin.angle, if right { 180 } else { 0 });
            assert_eq!(pin.length_nm, if hd { 5_080_000 } else { 3_810_000 });
            check_contact(body, pin.position_nm[1], hd, right, socket);
            if hd {
                assert!(pin.name.is_empty());
            } else if row == 1 && matches!(width, 7 | 12) {
                assert_eq!(pin.name, format!("P{pad}"));
            } else {
                assert_eq!(pin.name, number);
            }
            let y = if hd {
                grid * 1_574_800 + 482_600
            } else {
                grid * 1_727_200
            };
            let label_y = y + if hd { 870_000 } else { 1_150_000 };
            let fill = if socket { Fill::None } else { Fill::Outline };
            assert!(
                body.artwork.graphics.iter().any(|g| g.fill == fill
                    && matches!(&g.geometry, Geometry::Circle{center,..} if *center==[x,y])),
                "face pad {pad}"
            );
            assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,Geometry::Text{label} if label.value==number && label.at==[x,label_y])),"label for pad {pad}");
        }
    }
    assert_eq!(
        body.pins.len(),
        pad + usize::from(body.terminal("SH").is_some())
    );
    check_markers(body, pad, socket);
    Ok(())
}

#[test]
fn dsub_mating_faces_keep_pin_order_and_shell_wiring() -> Result<(), String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Connector.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("dsub.tsm");
    for (series, rows, shield_y) in [
        ("DE9", &[5, 4][..], -15_240_000),
        ("DA15", &[8, 7], -22_860_000),
        ("DB25", &[13, 12], -35_560_000),
        ("DC37", &[19, 18], -50_800_000),
        ("DE15", &[5, 5, 5], -17_780_000),
    ] {
        let density = if series == "DE15" { "_HighDensity" } else { "" };
        for gender in ["Pins", "Socket"] {
            for mounting in ["", "_MountingHoles"] {
                let name = format!("{series}_{gender}{density}{mounting}");
                let body = verify_wired_styles(find(&items, &name)?, 1, &path)?;
                for pin in &body.pins {
                    assert_eq!(pin.electrical, "passive");
                    assert_eq!(pin.shape, "line");
                }
                check_shell(&body, shield_y, !mounting.is_empty(), rows.len() == 3)?;
                check_face(&body, rows, gender == "Socket")?;
            }
        }
    }
    Ok(())
}
