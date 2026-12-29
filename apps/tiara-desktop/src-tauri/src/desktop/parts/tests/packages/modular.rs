use super::super::{Item, cern::find, wiring::verify_wired_styles};
use super::{
    Edit, Editor, Fixture, Point, at, files, netlist, package, placement, saved, select_package,
};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

const PITCH: i32 = 2_540_000;

fn connectors() -> Result<Vec<Item>, String> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Connector.kicad_sym");
    files::load(&file, None)
}

fn line(body: &Drawing, segment: &[[i32; 2]]) -> bool {
    body.artwork
        .graphics
        .iter()
        .any(|g| matches!(&g.geometry,Geometry::Polyline{points}if points.as_slice()==segment))
}

fn terminal(body: &Drawing, number: &str, position: [i32; 2], angle: i32) -> Result<(), String> {
    let p = body
        .terminal(number)
        .ok_or_else(|| format!("lost pad {number}"))?;
    assert_eq!(p.position_nm, position, "{number}");
    assert_eq!(p.electrical, "passive");
    assert_eq!(i32::from(p.angle), angle);
    assert_eq!(p.length_nm, PITCH);
    Ok(())
}

// The inset faces the viewer with the latch on the right. Empty positions
// occupy the same pitch as contacts, even on a partially populated jack.
fn check_face(body: &Drawing, positions: i32, count: i32) {
    const CENTER: i32 = 1_650_000;
    const HALF_PITCH: i32 = 325_000;
    const WALL: i32 = -5_575_000;
    let top = CENTER + (positions + 1) * HALF_PITCH;
    let bottom = 2 * CENTER - top;
    assert!(line(
        body,
        &[
            [WALL, bottom],
            [WALL, top],
            [-1_735_000, top],
            [-1_735_000, 2_850_000],
            [-1_255_000, 2_850_000],
            [-1_255_000, 2_370_000],
            [-775_000, 2_370_000],
            [-775_000, 930_000],
            [-1_255_000, 930_000],
            [-1_255_000, 450_000],
            [-1_735_000, 450_000],
            [-1_735_000, bottom],
            [WALL, bottom],
        ]
    ));
    let art = &body.artwork.graphics;
    let mut strokes = art.iter().filter(|g| {
        matches!(&g.geometry, Geometry::Polyline { points }
        if matches!(points.as_slice(), [[WALL, _], _]))
    });
    assert_eq!(i32::try_from(strokes.clone().count()), Ok(count));
    assert!(strokes.all(|g| g.stroke.width_nm == 254_000));
    let caption = format!("{positions}P{count}C");
    assert!(
        art.iter()
            .any(|g| matches!(&g.geometry, Geometry::Text { label }
        if label.value == caption && label.at == [-3_175_000, bottom - 1_700_000]
            && label.size_nm == [1_016_000; 2] && label.justify.is_empty()))
    );
    for slot in 0..positions {
        let offset = 2 * slot + 1 - positions;
        let y = CENTER + offset * HALF_PITCH;
        assert_eq!(
            line(body, &[[WALL, y], [WALL + 480_000, y]]),
            offset.abs() < count,
            "{positions}P{count}C slot {slot}"
        );
    }
}

fn jack(body: &Drawing, unit: u16, positions: i32, count: i32, shield: bool) -> Result<(), String> {
    check_face(body, positions, count);
    let art = &body.artwork.graphics;
    assert_eq!(
        i32::try_from(
            art.iter()
                .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
                .count()
        ),
        Ok(count)
    );
    for n in 1..=count {
        let y = (n - count / 2) * PITCH;
        let number = n + 12 * (i32::from(unit) - 1);
        terminal(body, &number.to_string(), [4 * PITCH, y], 180)?;
        assert!(art.iter().any(|g|matches!(&g.geometry,Geometry::Arc{start,mid,end}if *start==[508_000,y-889_000]&& *mid==[1_397_000,y]&& *end==[508_000,y+889_000])));
        assert!(line(body, &[[1_397_000, y], [3 * PITCH, y]]));
    }
    let bottom = -PITCH * (positions / 2);
    assert_eq!(body.terminal("SH").is_some(), shield);
    if shield {
        terminal(body, "SH", [0, bottom - PITCH], 90)?;
        assert!(line(body, &[[0, bottom], [0, bottom + 1_016_000]]));
        assert!(art.iter().any(|g| g.stroke.pattern == "dash"));
    }
    Ok(())
}

#[test]
fn modular_jacks_preserve_populated_positions_and_shields() -> Result<(), String> {
    let items = connectors()?;
    let f = Fixture::new()?;
    let file = f.0.join("socket.tsm");
    let mut verified = 0;
    for (positions, count, models) in [
        (4, 2, &["4P2C"][..]),
        (4, 4, &["4P4C", "RJ9", "RJ10", "RJ22"][..]),
        (6, 2, &["6P2C", "RJ11"][..]),
        (6, 4, &["6P4C", "RJ13", "RJ14"][..]),
        (6, 6, &["6P6C", "RJ12", "RJ18", "RJ25"][..]),
        (8, 4, &["8P4C", "RJ38", "RJ48"][..]),
        (
            8,
            8,
            &[
                "8P8C", "RJ31", "RJ32", "RJ33", "RJ34", "RJ35", "RJ41", "RJ45", "RJ49", "RJ61",
            ][..],
        ),
    ] {
        for model in models {
            for suffix in ["", "_Shielded"] {
                let item = find(&items, &format!("{model}{suffix}"))?;
                let body = verify_wired_styles(item, 1, &file)?;
                let shield = !suffix.is_empty();
                jack(&body, 1, positions, count, shield)?;
                assert_eq!(
                    i32::try_from(body.pins.len()),
                    Ok(count + i32::from(shield))
                );
                verified += 1;
            }
        }
    }
    assert_eq!(verified, 54);
    Ok(())
}

#[test]
fn led_jacks_keep_cathodes_at_the_upper_pads_on_each_unit() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("led.tsm");
    let items = connectors()?;
    for model in ["8P8C_LED", "RJ45_LED"] {
        for (suffix, units) in [("", 1), ("_Shielded", 1), ("_Shielded_x2", 2)] {
            let item = find(&items, &format!("{model}{suffix}"))?;
            for unit in 1..=units {
                let body = verify_wired_styles(item, unit, &path)?;
                jack(&body, unit, 8, 8, !suffix.is_empty())?;
                assert_eq!(body.pins.len(), 12 + usize::from(!suffix.is_empty()));
                for (first, y) in [(9, 8_890_000), (11, -6_350_000)] {
                    let cathode = first + 12 * (unit - 1);
                    terminal(&body, &cathode.to_string(), [-4 * PITCH, y + PITCH / 2], 0)?;
                    terminal(
                        &body,
                        &(cathode + 1).to_string(),
                        [-4 * PITCH, y - PITCH / 2],
                        0,
                    )?;
                    assert!(line(
                        &body,
                        &[[-5_588_000, y + 635_000], [-4_064_000, y + 635_000]]
                    ));
                    let tip = [-4_826_000, y + 635_000];
                    assert!(line(
                        &body,
                        &[
                            tip,
                            [-5_588_000, y - 635_000],
                            [-4_064_000, y - 635_000],
                            tip
                        ]
                    ));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn dual_port_shields_join_only_within_the_same_jack() -> Result<(), String> {
    let f = Fixture::new()?;
    let path = f.0.join("shields.tsm");
    let items = connectors()?;
    for name in ["RJ45_LED_Shielded_x2", "8P8C_LED_Shielded_x2"] {
        let item = find(&items, name)?;
        let mut editor = Editor::default();
        for (row, first) in [(0, 1), (1, 2)] {
            let entry = placement(item, first, 1)?;
            let state = editor.place_model(&entry, Point::new(40, 40 + 70 * row))?;
            let part = state.parts.last().ok_or("lost first port")?;
            let from = at(part, "SH")?;
            let mut other = placement(item, 3 - first, 2)?;
            select_package(&mut other, package(part)?)?;
            editor.edit(Edit::Wire {
                from,
                to: Point::new(from.x, from.y + 3),
            })?;
            editor.place_model(&other, Point::new(110, 40 + 70 * row))?;
        }
        let doc = saved(&mut editor, &path)?;
        assert_eq!(netlist::nets(&doc).len(), 2);
        for pair in doc.parts().as_chunks::<2>().0 {
            let net = netlist::net_at(&doc, at(&pair[0], "SH")?).ok_or("lost shield")?;
            assert_eq!(net.pins.len(), 2);
            assert!(net.holds(at(&pair[1], "SH")?));
        }
    }
    Ok(())
}
