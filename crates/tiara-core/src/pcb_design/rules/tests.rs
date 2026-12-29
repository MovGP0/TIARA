use super::{BoardTemplate, Layer, NetClass, NetRule, Rules};
use crate::pcb_design::{Edit, Layout, tests::pair};

type Test = Result<(), Box<dyn std::error::Error>>;

fn power() -> Rules {
    Rules {
        layers: 2,
        width: 0.3175,
        clearance: 0.2,
        grid: 0.1,
        classes: vec![NetClass {
            name: "Power".into(),
            width: 0.635,
        }],
        nets: vec![NetRule {
            net: "A".into(),
            class: Some("Power".into()),
            width: None,
        }],
    }
}

#[test]
fn class_inheritance_overrides_and_existing_copper_round_trip() -> Test {
    let mut layout = pair();
    let mut rules = power();
    layout.apply(&Edit::Rules {
        rules: rules.clone(),
        resize: false,
    })?;
    layout.apply(&Edit::AutoRoute)?;
    assert_eq!(layout.tracks.len(), 1);
    assert!(25.0_f64.mul_add(-0.0254, layout.tracks[0].width).abs() < 1e-10);
    assert!(
        12.5_f64
            .mul_add(-0.0254, layout.rules.width_for("other"))
            .abs()
            < 1e-10
    );
    let previous = layout.tracks.clone();
    rules.nets[0].width = Some(0.9);
    layout.apply(&Edit::Rules {
        rules: rules.clone(),
        resize: false,
    })?;
    assert_eq!(layout.tracks, previous);
    assert!((layout.rules.width_for("A") - 0.9).abs() < 1e-10);
    layout.apply(&Edit::Rules {
        rules,
        resize: true,
    })?;
    assert!((layout.tracks[0].width - 0.9).abs() < 1e-10);
    assert_eq!(layout.tracks[0].points, previous[0].points);
    assert_eq!(layout.tracks[0].net, previous[0].net);
    let reopened: Layout = serde_json::from_slice(&serde_json::to_vec(&layout)?)?;
    reopened.validate()?;
    assert_eq!(layout, reopened);
    Ok(())
}

#[test]
fn invalid_rules_never_change_assignments_or_copper() -> Test {
    let mut layout = pair();
    layout.apply(&Edit::AutoRoute)?;
    let old = layout.clone();
    for mutate in [
        (|r: &mut Rules| r.layers = 3) as fn(&mut Rules),
        |r| r.grid = 0.0,
        |r| r.clearance = f64::NAN,
        |r| r.width = 100.1,
        |r| r.nets[0].net = "absent".into(),
        |r| r.nets[0].width = Some(-1.0),
        |r| r.classes[0].width = f64::INFINITY,
        |r| r.classes.clear(),
        |r| {
            r.classes.push(NetClass {
                name: "power".into(),
                width: 0.3,
            });
        },
        |r| r.nets.push(r.nets[0].clone()),
    ] {
        let mut rules = power();
        mutate(&mut rules);
        assert!(
            layout
                .apply(&Edit::Rules {
                    rules,
                    resize: true
                })
                .is_err()
        );
        assert_eq!(layout, old);
    }
    layout.rules = power();
    layout.tracks[0].layer = Layer::Back;
    let original = layout.clone();
    assert!(
        layout
            .apply(&Edit::Rules {
                rules: Rules::default(),
                resize: true
            })
            .is_err()
    );
    assert_eq!(layout, original);
    Ok(())
}

#[test]
fn portable_templates_reject_stale_assignments_and_unknown_revisions() -> Test {
    let mut setup = BoardTemplate {
        width: 100.,
        height: 70.,
        rules: power(),
        auto_place: true,
        auto_route: true,
    };
    assert!(setup.encode().is_err());
    setup.rules.nets.clear();
    let bytes = setup.encode()?;
    assert_eq!(BoardTemplate::decode(&bytes)?, setup);
    let mut bad: serde_json::Value = serde_json::from_slice(&bytes)?;
    bad["format"] = "TIARA-PCB-TEMPLATE-2".into();
    assert!(BoardTemplate::decode(&serde_json::to_vec(&bad)?).is_err());
    assert!(BoardTemplate::decode(&bytes[..bytes.len() / 2]).is_err());
    assert!(BoardTemplate::decode(&vec![0; 128 * 1024 + 1]).is_err());
    setup.auto_place = false;
    assert!(setup.encode().is_err());
    setup.auto_place = true;
    setup.width = 0.0;
    assert!(setup.encode().is_err());
    Ok(())
}

#[test]
fn starter_templates_use_millimetres_and_preserve_fractional_mils() -> Test {
    let mil = 0.0254;
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/pcb");
    for (name, layers, grid, spacing) in [
        ("front-mil", 1, 25. * mil, 12.5 * mil),
        ("Sensor", 2, 0.5, 10. * mil),
        ("two-layer-mil", 2, 25. * mil, 12.5 * mil),
        ("two-layer-fine-mil", 2, 25. * mil / 3., 25. * mil / 3.),
        ("two-layer-metric", 2, 0.1, 0.2),
        ("four-layer-metric", 4, 0.1, 0.15),
    ] {
        let bytes = std::fs::read(directory.join(format!("{name}.tiaratemplate")))?;
        let template = BoardTemplate::decode(&bytes)?;
        assert_eq!(template.rules.layers, layers);
        assert!((template.rules.grid - grid).abs() < 1e-10);
        assert!((template.rules.clearance - spacing).abs() < 1e-10);
        assert_eq!(BoardTemplate::decode(&template.encode()?)?, template);
    }
    Ok(())
}
