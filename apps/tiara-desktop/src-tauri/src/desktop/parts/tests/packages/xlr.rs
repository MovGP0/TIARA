use super::super::{
    Asset, Fixture,
    cern::find,
    files,
    wiring::{probe_unit, verify_wired_styles},
};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const GROUPS: &[(bool, &str, &[&str])] = &[
    (
        true,
        "",
        &[
            "NC3FAAH",
            "NC3FAAH-0",
            "NC3FAAV",
            "NC3FAAV-0",
            "NC3FAH",
            "NC3FAH-0",
            "NC3FAHL-0",
            "NC3FAHR-0",
            "NC3FAV",
            "NC3FAV-0",
        ],
    ),
    (
        true,
        "1 = SH + panel",
        &[
            "NC3FAAH1",
            "NC3FAAH1-0",
            "NC3FAAH1-DA",
            "NC3FAAV1",
            "NC3FAAV1-0",
            "NC3FAAV1-DA",
            "NC3FAH1",
            "NC3FAH1-0",
            "NC3FAH1-DA",
            "NC3FAHL1",
            "NC3FAHL1-0",
            "NC3FAHR1",
            "NC3FAHR1-0",
            "NC3FAV1",
            "NC3FAV1-0",
            "NC3FAV1-DA",
            "NC3FBH1",
            "NC3FBH1-B",
            "NC3FBH1-DA",
            "NC3FBH1-E",
            "NC3FBHL1",
            "NC3FBV1",
            "NC3FBV1-0",
            "NC3FBV1-B",
            "NC3FBV1-DA",
        ],
    ),
    (
        true,
        "SH + panel",
        &[
            "NC3FAAH2",
            "NC3FAAH2-0",
            "NC3FAAV2",
            "NC3FAAV2-0",
            "NC3FAH2",
            "NC3FAH2-DA",
            "NC3FAH2-0",
            "NC3FAHR2",
            "NC3FAHR2-0",
            "NC3FAV2",
            "NC3FAV2-DA",
            "NC3FAV2-0",
            "NC3FBH2",
            "NC3FBH2-DA",
            "NC3FBH2-B",
            "NC3FBH2-E",
            "NC3FBV2",
            "NC3FBV2-DA",
            "NC3FBV2-B",
        ],
    ),
    (
        false,
        "SH + panel",
        &[
            "NC3MAAH",
            "NC3MAAV",
            "NC3MAH",
            "NC3MAV",
            "NC3MBH",
            "NC3MBH-B",
            "NC3MBH-E",
            "NC3MBHL",
            "NC3MBHL-B",
            "NC3MBHR",
            "NC3MBHR-B",
            "NC3MBV",
            "NC3MBV-B",
            "NC3MBV-E",
        ],
    ),
    (
        false,
        "SH",
        &[
            "NC3MAHL",
            "NC3MAHR",
            "NC3MAAH-0",
            "NC3MAAV-0",
            "NC3MAH-0",
            "NC3MAV-0",
            "NC3MBH-0",
            "NC3MBV-0",
        ],
    ),
    (
        false,
        "1 = SH + panel",
        &["NC3MAAH-1", "NC3MAAV-1", "NC3MBH-1", "NC3MBV-1"],
    ),
];

fn check_contacts(body: &Drawing, female: bool, extra_marks: usize) {
    let graphics = &body.artwork.graphics;
    let arcs = graphics
        .iter()
        .filter(|g| matches!(&g.geometry, Geometry::Arc { .. }))
        .count();
    let filled_marks = graphics
        .iter()
        .filter(|g| g.fill == Fill::Outline && matches!(&g.geometry, Geometry::Rectangle { .. }))
        .count();
    let expected_marks = if female { (3, 0) } else { (0, 3 + extra_marks) };
    assert_eq!(
        (arcs, filled_marks),
        expected_marks,
        "socket arcs and filled plug marks"
    );
}

fn check_face(body: &Drawing, female: bool) {
    check_contacts(body, female, 0);
    let graphics = &body.artwork.graphics;
    let ring_fill = if female { Fill::None } else { Fill::Outline };
    let pad_one_x = if female { 1_220_000 } else { -1_220_000 };
    for (number, x, ring_y, label_y) in [
        ("1", pad_one_x, 2_100_000, 2_970_000),
        ("2", -pad_one_x, 2_100_000, 2_970_000),
        ("3", 0, 430_000, 1_300_000),
    ] {
        assert!(
            graphics.iter().any(|g| g.fill == ring_fill
                && matches!(
                    &g.geometry,
                    Geometry::Circle { center, radius_nm: 310_000 } if *center == [x, ring_y]
                )),
            "face ring for pad {number}"
        );
        assert!(
            graphics.iter().any(|g| matches!(
                &g.geometry,
                Geometry::Text { label } if label.value == number && label.at == [x, label_y]
            )),
            "face label for pad {number}"
        );
    }
}

fn check_terminals(body: &Drawing, ground: bool) -> Result<(), String> {
    assert_eq!(body.pins.len(), 3 + usize::from(ground));
    for (number, position, angle) in [
        ("1", [-7_620_000, 0], 0),
        ("2", [7_620_000, 0], 180),
        ("3", [0, -7_620_000], 90),
        ("G", [-2_540_000, -7_620_000], 90),
    ] {
        if number == "G" && !ground {
            continue;
        }
        let pin = body
            .terminal(number)
            .ok_or_else(|| format!("lost pad {number}"))?;
        assert_eq!(pin.position_nm, position);
        assert_eq!(pin.angle, angle);
        assert_eq!(pin.length_nm, 2_540_000);
        assert_eq!(pin.electrical, "passive");
        assert_eq!(pin.shape, "line");
    }
    Ok(())
}

fn has_label(body: &Drawing, text: &str) -> bool {
    body.artwork
        .graphics
        .iter()
        .any(|g| matches!(&g.geometry, Geometry::Text { label } if label.value == text))
}

#[test]
fn neutrik_mating_faces_and_shell_designations_survive_wiring() -> Result<(), String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Connector_Audio.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("neutrik.tsm");
    for &(female, shell, names) in GROUPS {
        for &name in names {
            let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
            check_terminals(&body, matches!(shell, "SH" | "SH + panel"))?;
            check_face(&body, female);
            for marker in ["1 = SH + panel", "SH", "SH + panel", "G"] {
                assert_eq!(has_label(&body, marker), shell == marker, "{name} {marker}");
            }
        }
    }
    for name in ["NC3MAFH-PH", "NC3MAMH-PH"] {
        let body = verify_wired_styles(find(&items, name)?, 1, &path)?;
        check_terminals(&body, false)?;
        assert!(has_label(&body, "MSTB"));
        check_contacts(&body, false, 3);
        for x in [-1_650_000, 0, 1_650_000] {
            assert!(body.artwork.graphics.iter().any(|g| g.fill == Fill::Outline
                && matches!(
                    &g.geometry, Geometry::Rectangle { start, end }
                        if *start == [x - 260_000, 2_260_000] && *end == [x + 260_000, 1_740_000]
                )));
        }
    }
    Ok(())
}

#[test]
fn generic_xlr_has_both_mating_views_at_the_same_endpoints() -> Result<(), String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Connector_Audio.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("generic.tsm");
    for name in ["XLR3", "XLR3_Ground"] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(
            symbol.body_styles,
            ["Standard", "IEC 60617 socket", "IEC 60617 pin"]
        );
        let (original, _) = probe_unit(item, 1, 1, &[], &path)?;
        for style in [2, 3] {
            let (probes, body) = probe_unit(item, 1, style, &[], &path)?;
            assert_eq!(original, probes);
            check_terminals(&body, name == "XLR3_Ground")?;
            check_face(&body, style == 2);
        }
    }
    Ok(())
}

fn check_changeover(body: &Drawing) -> Result<(), String> {
    assert_eq!(body.pins.len(), 3);
    for (number, x, y) in [
        ("N", -7_620_000, 0),
        ("NC", 7_620_000, 2_540_000),
        ("NO", 7_620_000, -2_540_000),
    ] {
        let pin = body.terminal(number).ok_or("lost switch contact")?;
        assert_eq!(pin.position_nm, [x, y]);
        assert_eq!(pin.electrical, "passive");
        assert_eq!(pin.shape, "line");
    }
    // Unmated, the blade runs from N to NC. Its ends touch the contact rings.
    assert!(body.artwork.graphics.iter().any(|g|matches!(&g.geometry,
        Geometry::Polyline { points } if points.as_slice() == [[-2_271_670, 134_160], [2_271_670, 2_405_840]]
    )));
    Ok(())
}

fn check_da_socket(body: &Drawing) -> Result<(), String> {
    for (number, position) in [
        ("1", [-7_620_000, 0]),
        ("2", [-7_620_000, -2_540_000]),
        ("3", [0, -7_620_000]),
        ("4", [7_620_000, -2_540_000]),
        ("5", [7_620_000, 0]),
        ("G", [-2_540_000, -7_620_000]),
    ] {
        let pin = body
            .terminal(number)
            .ok_or_else(|| format!("missing DA pad {number}"))?;
        assert_eq!(pin.position_nm, position, "DA pad {number}");
        assert_eq!(pin.length_nm, 2_540_000);
    }
    assert!(has_label(body, "SH + panel"));
    assert!(!has_label(body, "1 = SH + panel"));
    Ok(())
}

fn check_insert(body: &Drawing, poles: usize, female: bool, ground: bool) -> Result<(), String> {
    let graphics = &body.artwork.graphics;
    assert_eq!(body.pins.len(), poles + usize::from(ground));
    assert_eq!(body.terminal("G").is_some(), ground);
    assert!(body.pins.iter().all(|pin| pin.shape == "line"
        && pin.electrical == "passive"
        && pin.length_nm == 2_540_000));
    let arcs = graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Arc { .. }))
        .count();
    let bars = graphics
        .iter()
        .filter(|g| matches!(g.geometry, Geometry::Rectangle { .. }) && g.fill == Fill::Outline)
        .count();
    assert_eq!((arcs, bars), if female { (poles, 0) } else { (0, poles) });
    if poles == 3 {
        check_face(body, female);
        return Ok(());
    }
    if poles >= 5 {
        for number in 1..=poles {
            let pin = body
                .terminal(&number.to_string())
                .ok_or("missing numbered contact")?;
            assert_eq!(pin.name, format!("P{number}"));
        }
    }
    // Front views with the key up. The six-pole option has a central contact.
    let positions: &[(i32, i32, i32)] = match poles {
        4 => &[
            (-1_420, 2_050, 2_770),
            (-700, 740, 1_460),
            (700, 740, 1_460),
            (1_420, 2_050, 2_770),
        ],
        5 => &[
            (-1_380, 2_350, 3_080),
            (-1_100, 940, 1_630),
            (0, 350, 1_080),
            (1_100, 940, 1_630),
            (1_380, 2_350, 3_080),
        ],
        6 => &[
            (-1_530, 910, 1_690),
            (-1_600, -460, 220),
            (-580, -1_620, -920),
            (880, -1_500, -800),
            (1_750, 0, 780),
            (0, 0, 780),
        ],
        _ => return Err("unexpected pole count".into()),
    };
    for (index, &(x, y, label_y)) in positions.iter().enumerate() {
        let x = x * if female { -1000 } else { 1000 };
        let fill = if female { Fill::None } else { Fill::Outline };
        assert!(graphics.iter().any(|g| g.fill == fill
            && matches!(&g.geometry,
            Geometry::Circle{center,radius_nm:235_000} if *center == [x,y*1000])));
        let number = (index + 1).to_string();
        assert!(
            graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Text{label}
            if label.value==number && label.at==[x,label_y*1000]))
        );
    }
    Ok(())
}

#[test]
fn switched_and_multipole_xlr_preserve_each_unit_and_contact() -> Result<(), String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Connector_Audio.kicad_sym");
    let items = files::load(&file, None)?;
    let f = Fixture::new()?;
    let path = f.0.join("xlr-units.tsm");
    for (name, poles, ground, switched) in [
        ("NC3FBV2-SW", 3, true, true),
        ("NC3MBV-SW", 3, true, true),
        ("NC4FAH", 4, true, false),
        ("NC4FAH-0", 4, true, false),
        ("NC4FAV", 4, true, false),
        ("NC4FAV-0", 4, true, false),
        ("NC4FBH", 4, true, false),
        ("NC4FBV", 4, true, false),
        ("NC4MAH", 4, true, false),
        ("NC4MAV", 4, true, false),
        ("NC4MBH", 4, true, false),
        ("NC4MBV", 4, true, false),
        ("NC5FAH", 5, true, false),
        ("NC5FAH-0", 5, true, false),
        ("NC5FAH-DA", 5, true, false),
        ("NC5FAV", 5, true, false),
        ("NC5FAV-DA", 5, true, false),
        ("NC5FAV-SW", 5, true, true),
        ("NC5FBH", 5, true, false),
        ("NC5FBH-B", 5, true, false),
        ("NC5FBV", 5, true, false),
        ("NC5FBV-B", 5, true, false),
        ("NC5FBV-SW", 5, true, true),
        ("NC5MAH", 5, true, false),
        ("NC5MAV", 5, true, false),
        ("NC5MAV-SW", 5, true, true),
        ("NC5MBH", 5, true, false),
        ("NC5MBH-B", 5, true, false),
        ("NC5MBV", 5, true, false),
        ("NC5MBV-B", 5, true, false),
        ("NC5MBV-SW", 5, true, true),
        ("XLR3_Ground_Switched", 3, true, true),
        ("XLR3_Switched", 3, false, true),
        ("XLR4", 4, false, false),
        ("XLR4_Ground", 4, true, false),
        ("XLR5", 5, false, false),
        ("XLR5_Ground", 5, true, false),
        ("XLR5_Ground_Switched", 5, true, true),
        ("XLR6", 6, false, false),
    ] {
        let item = find(&items, name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let generic = name.starts_with("XLR");
        let styles = if generic { 3 } else { 2 };
        assert_eq!(symbol.body_styles.len(), usize::from(styles), "{name}");
        if poles == 6 {
            assert!(symbol.body_styles[1..].iter().all(|s| s.contains("5+1")));
        }
        for unit in 1..=if switched { 2 } else { 1 } {
            let (standard, _) = probe_unit(item, unit, 1, &[], &path)?;
            for style in 2..=styles {
                let (probes, body) = probe_unit(item, unit, style, &[], &path)?;
                assert_eq!(standard, probes, "{name} unit {unit}");
                if unit == 2 {
                    check_changeover(&body)?;
                } else {
                    let female = if generic {
                        style == 2
                    } else {
                        name.as_bytes()[3] == b'F'
                    };
                    check_insert(&body, poles, female, ground)?;
                    if name.ends_with("-DA") {
                        check_da_socket(&body)?;
                    } else if ground {
                        let marker = if generic { "G" } else { "SH + panel" };
                        assert!(has_label(&body, marker), "{name}");
                    }
                }
            }
        }
    }
    Ok(())
}
