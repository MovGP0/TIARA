use super::super::{Asset, Fixture, cern::find, files, wiring::probe_unit};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

fn segment(body: &Drawing, points: &[[i32; 2]]) -> bool {
    body.artwork
        .graphics
        .iter()
        .any(|g| matches!(&g.geometry,Geometry::Polyline{points:line} if line.as_slice()==points))
}

fn check_mating_view(body: &Drawing, count: usize, female: bool) {
    let graphics = &body.artwork.graphics;
    let arcs = graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
        .count();
    let bars = graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline && matches!(g.geometry, Geometry::Rectangle { .. }))
        .count();
    assert_eq!((arcs, bars), if female { (count, 0) } else { (0, count) });
    let marks: &[(&str, i32, i32)] = match count {
        2 => &[("1+", 0, 1280), ("1-", -1280, 0)],
        3 => &[("1", -1480, 2100), ("2", 1480, 2100), ("3", 0, 400)],
        4 => &[
            ("1+", 0, 1280),
            ("1-", -1280, 0),
            ("2+", 0, -1280),
            ("2-", 1280, 0),
        ],
        _ => &[
            ("1+", 0, 1280),
            ("1-", -905, 905),
            ("2+", -1280, 0),
            ("2-", -905, -905),
            ("3+", 0, -1280),
            ("3-", 905, -905),
            ("4+", 1280, 0),
            ("4-", 905, 905),
        ],
    };
    let fill = if female { Fill::None } else { Fill::Outline };
    for &(number, x, y) in marks {
        assert!(body.terminal(number).is_some());
        let x = if female { -x } else { x };
        assert!(graphics.iter().any(|g| g.fill == fill
            && matches!(&g.geometry,
            Geometry::Circle{center,..} if *center==[x*1000,y*1000])));
        // Pad 3 on the XLR insert has its label to the side of the bottom contact.
        let label_x = if number == "3" {
            if female { 1 } else { -1 }
        } else {
            x.signum()
        };
        assert!(graphics.iter().any(|g|matches!(&g.geometry,
            Geometry::Text{label} if label.value == number && label.at[0].signum() == label_x && label.at[1].signum() == y.signum())));
    }
}

fn check_auxiliary(body: &Drawing, base: &str) {
    if base.contains("Combo") && base.starts_with("SpeakON") {
        assert!(body.artwork.graphics.iter().any(|g| matches!(&g.geometry,
            Geometry::Text{label} if label.value=="TS" && label.at==[0,0])));
    }
    if base.starts_with("XLR") {
        assert_eq!(body.terminal("G").is_some(), base.contains("Ground"));
        let switched = base.contains("GroundSwitch");
        assert_eq!(body.terminal("GN").is_some(), switched);
        assert_eq!(
            segment(
                body,
                &[
                    [-5_080_000, -5_080_000],
                    [-5_080_000, -4_550_000],
                    [-2_150_000, -4_550_000]
                ]
            ),
            switched
        );
    } else if base.ends_with("Switch") {
        assert_eq!(body.pins.len(), 8);
        for n in ["1+N", "1-N", "2+N", "2-N"] {
            assert!(body.terminal(n).is_some());
        }
        for s in [-1, 1] {
            let end = 5_080_000 * s;
            let blade = 4_580_000 * s;
            assert!(segment(
                body,
                &[[-2_540_000, end], [-2_540_000, blade], [350_000, blade]]
            ));
            assert!(segment(
                body,
                &[[end, 2_540_000], [blade, 2_540_000], [blade, -350_000]]
            ));
        }
    }
}

const MODELS: &[(&str, &str)] = &[
    ("NCJ10FI-H", "XLR3_AudioJack3_Combo_GroundSwitch_Switch"),
    ("NCJ10FI-H-0", "XLR3_AudioJack3_Combo_GroundSwitch_Switch"),
    ("NCJ10FI-V", "XLR3_AudioJack3_Combo_GroundSwitch_Switch"),
    ("NCJ10FI-V-0", "XLR3_AudioJack3_Combo_GroundSwitch_Switch"),
    ("NCJ5FI-H", "XLR3_AudioJack2_Combo_Ground"),
    ("NCJ5FI-H-0", "XLR3_AudioJack2_Combo_Ground"),
    ("NCJ5FI-V", "XLR3_AudioJack2_Combo_Ground"),
    ("NCJ5FI-V-0", "XLR3_AudioJack2_Combo_Ground"),
    ("NCJ6FA-H", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FA-H-0", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FA-H-DA", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FA-V", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FA-V-0", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FA-V-DA", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FI-H", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FI-H-0", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FI-V", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ6FI-V-0", "XLR3_AudioJack3_Combo_Ground"),
    ("NCJ9FI-H", "XLR3_AudioJack3_Combo_Ground_Switch"),
    ("NCJ9FI-H-0", "XLR3_AudioJack3_Combo_Ground_Switch"),
    ("NCJ9FI-V", "XLR3_AudioJack3_Combo_Ground_Switch"),
    ("NCJ9FI-V-0", "XLR3_AudioJack3_Combo_Ground_Switch"),
    ("NL2MDXX-H-3", "SpeakON_NL2"),
    ("NL2MDXX-V", "SpeakON_NL2"),
    ("NL4MDXX-H-2", "SpeakON_NL4"),
    ("NL4MDXX-H-3", "SpeakON_NL4"),
    ("NL4MDXX-V", "SpeakON_NL4"),
    ("NL4MDXX-V-2", "SpeakON_NL4"),
    ("NL4MDXX-V-3", "SpeakON_NL4"),
    ("NL8MDXX-V", "SpeakON_NL8"),
    ("NL8MDXX-V-3", "SpeakON_NL8"),
    ("NLJ2MDXX-H", "SpeakON_NL2_AudioJack2_Combo"),
    ("NLJ2MDXX-V", "SpeakON_NL2_AudioJack2_Combo"),
    ("NLT4MD-V", "SpeakON_NL4"),
    ("SpeakON_NL2", "SpeakON_NL2"),
    (
        "SpeakON_NL2_AudioJack2_Combo",
        "SpeakON_NL2_AudioJack2_Combo",
    ),
    ("SpeakON_NL4", "SpeakON_NL4"),
    ("SpeakON_NL4_Switch", "SpeakON_NL4_Switch"),
    ("SpeakON_NL8", "SpeakON_NL8"),
    ("XLR3_AudioJack2_Combo", "XLR3_AudioJack2_Combo"),
    (
        "XLR3_AudioJack2_Combo_Ground",
        "XLR3_AudioJack2_Combo_Ground",
    ),
    ("XLR3_AudioJack3_Combo", "XLR3_AudioJack3_Combo"),
    (
        "XLR3_AudioJack3_Combo_Ground",
        "XLR3_AudioJack3_Combo_Ground",
    ),
    (
        "XLR3_AudioJack3_Combo_GroundSwitch_Switch",
        "XLR3_AudioJack3_Combo_GroundSwitch_Switch",
    ),
    (
        "XLR3_AudioJack3_Combo_Ground_Switch",
        "XLR3_AudioJack3_Combo_Ground_Switch",
    ),
    (
        "XLR3_AudioJack3_Combo_Switch",
        "XLR3_AudioJack3_Combo_Switch",
    ),
];

#[test]
fn combo_and_speaker_polarity_and_break_contacts_survive_style_changes() -> Result<(), String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Connector_Audio.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("combo.tsm");
    for &(name, base) in MODELS {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let generic = name == base;
        let xlr = base.starts_with("XLR");
        let count = if xlr {
            3
        } else if base.starts_with("SpeakON_NL2") {
            2
        } else if base.starts_with("SpeakON_NL4") {
            4
        } else {
            8
        };
        let styles = if generic { 3 } else { 2 };
        assert_eq!(symbol.body_styles.len(), usize::from(styles));
        for unit in 1..=if xlr { 2 } else { 1 } {
            let (standard, _) = probe_unit(item, unit, 1, &[], &path)?;
            for style in 2..=styles {
                let (probes, body) = probe_unit(item, unit, style, &[], &path)?;
                assert_eq!(standard, probes, "{name} unit {unit}");
                assert!(
                    body.pins
                        .iter()
                        .all(|p| p.electrical == "passive" && p.shape == "line")
                );
                if unit == 1 {
                    check_mating_view(&body, count, if generic { style == 2 } else { xlr });
                    check_auxiliary(&body, base);
                } else {
                    let poles = if base.contains("Jack2") {
                        "S T"
                    } else if base.ends_with("_Switch") {
                        "S* R* T*"
                    } else {
                        "S R T"
                    };
                    super::phone::check_jack(&body, poles, "", false)?;
                }
            }
        }
    }
    Ok(())
}
