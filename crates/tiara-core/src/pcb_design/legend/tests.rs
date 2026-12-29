use super::{LIMIT, Legend, LegendLayer};
use crate::pcb_design::{Edit, Layout, tests::pair};
use serde_json::json;

type Test = Result<(), Box<dyn std::error::Error>>;

fn label() -> Legend {
    Legend {
        text: "R1 • 10 kΩ".into(),
        at: [9.25, 4.5],
        layer: LegendLayer::FrontSilk,
        height: 1.5,
        rotation: 0,
        mirrored: false,
    }
}

#[test]
fn insert_edit_remove_and_read_legacy_boards_without_touching_copper() -> Test {
    let mut original = pair();
    original.apply(&Edit::AutoRoute)?;
    let legacy = serde_json::to_value(&original)?;
    assert!(legacy.get("legends").is_none());
    let mut layout: Layout = serde_json::from_value(legacy)?;
    let insert = json!({
        "kind":"legend", "index":null,
        "legend":{
            "text":"R1 • 10 kΩ", "at":[9.25,4.5], "layer":"frontSilk",
            "height":1.5, "rotation":0, "mirrored":false
        }
    });
    layout.apply(&serde_json::from_value(insert.clone())?)?;
    assert_eq!(layout.legends, [label()]);
    let mut edit = insert;
    edit["index"] = json!(0);
    edit["legend"]["layer"] = json!("backAssembly");
    edit["legend"]["rotation"] = json!(359);
    edit["legend"]["mirrored"] = json!(true);
    edit["legend"]["height"] = json!(2.25);
    layout.apply(&serde_json::from_value(edit.clone())?)?;
    assert_eq!(layout.legends.len(), 1);
    assert_eq!(serde_json::to_value(&layout.legends[0])?, edit["legend"]);
    let mut restored: Layout = serde_json::from_slice(&serde_json::to_vec(&layout)?)?;
    restored.validate()?;
    assert_eq!(restored, layout);
    restored.apply(&serde_json::from_value(
        json!({"kind":"removeLegend","index":0}),
    )?)?;
    assert_eq!(restored, original);
    edit["legend"]["layer"] = json!("frontCopper");
    assert!(serde_json::from_value::<Edit>(edit).is_err());
    Ok(())
}

#[test]
fn rejected_changes_leave_text_and_board_dimensions_intact() -> Test {
    let mut layout = pair();
    layout.legends.push(label());
    let initial = layout.clone();
    for edit in [
        Edit::Resize {
            width: 9.,
            height: 12.,
        },
        Edit::Resize {
            width: 20.,
            height: 4.,
        },
        Edit::Legend {
            index: Some(1),
            legend: label(),
        },
        Edit::RemoveLegend { index: 1 },
    ] {
        assert!(layout.apply(&edit).is_err());
        assert_eq!(layout, initial);
    }
    for mutate in [
        (|l: &mut Legend| l.at = [f64::NAN, 1.]) as fn(&mut Legend),
        |l| l.at = [20.1, 0.],
        |l| l.at = [0., f64::INFINITY],
        |l| l.at = [0., -0.5],
        |l| l.height = f64::NAN,
        |l| l.height = 0.099,
        |l| l.height = 100.1,
        |l| l.rotation = 360,
        |l| l.text = "Ω".repeat(129),
        |l| l.text.clear(),
        |l| l.text = "  \u{200b}".into(),
        |l| l.text = "A\nB".into(),
        |l| l.text = "A\u{2028}B".into(),
        |l| l.text = "A\u{2029}B".into(),
        |l| l.text = "A\0B".into(),
    ] {
        let mut legend = label();
        mutate(&mut legend);
        assert!(
            layout
                .apply(&Edit::Legend {
                    index: Some(0),
                    legend: legend.clone()
                })
                .is_err()
        );
        assert_eq!(layout, initial);
        let mut invalid = layout.clone();
        invalid.legends[0] = legend;
        assert!(invalid.validate().is_err());
        assert!(invalid.kicad().is_err());
    }
    layout.apply(&Edit::Resize {
        width: 9.25,
        height: 4.5,
    })?;
    layout.validate()?;
    Ok(())
}

#[test]
fn unicode_character_and_item_bounds_apply_to_saved_and_edited_boards() -> Test {
    let mut layout = pair();
    layout.legends = vec![label(); LIMIT - 1];
    let mut legend = Legend {
        text: "⚡".repeat(128),
        height: 0.1,
        at: [0., 0.],
        ..label()
    };
    layout.apply(&Edit::Legend {
        index: None,
        legend: legend.clone(),
    })?;
    assert_eq!(layout.legends.len(), 1024);
    assert!(
        layout
            .apply(&Edit::Legend {
                index: None,
                legend: label()
            })
            .is_err()
    );
    legend.height = 100.;
    layout.apply(&Edit::Legend {
        index: Some(LIMIT - 1),
        legend,
    })?;
    layout.validate()?;
    layout.legends.push(label());
    assert!(layout.validate().is_err());
    Ok(())
}

#[test]
fn kicad_layers_follow_the_explicit_side_and_mirror_settings() -> Test {
    for (layer, id, key) in [
        (LegendLayer::FrontSilk, "F.SilkS", "frontSilk"),
        (LegendLayer::BackSilk, "B.SilkS", "backSilk"),
        (LegendLayer::FrontAssembly, "F.Fab", "frontAssembly"),
        (LegendLayer::BackAssembly, "B.Fab", "backAssembly"),
    ] {
        assert_eq!(serde_json::to_value(layer)?, key);
        for mirrored in [false, true] {
            let mut layout = pair();
            layout.legends.push(Legend {
                text: "10\" \\ (Ω)".into(),
                rotation: 47,
                mirrored,
                layer,
                ..label()
            });
            let text = String::from_utf8(layout.kicad()?)?;
            let line = text
                .lines()
                .find(|line| line.contains("(gr_text "))
                .ok_or("missing board text")?;
            assert!(line.contains(r#"(gr_text "10\" \\ (Ω)" (at 9.250000 4.500000 -47)"#));
            assert!(line.contains(&format!("(layer \"{id}\")")));
            assert!(line.contains("(font (size 1.500000 1.500000) (thickness 0.225000))"));
            assert_eq!(line.contains("(justify mirror)"), mirrored);
            assert_eq!(line.contains("(justify "), mirrored);
        }
    }
    Ok(())
}
