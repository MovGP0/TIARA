use super::*;

#[test]
fn result_defaults_preserve_other_keys_and_round_trip_between_instances() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("result-defaults-{}.json", std::process::id()));
    let mut settings = UserSettings::read(&path);
    settings.set("Owned.Other", "retained");
    let mut store = ResultPreferences::new(settings);
    for width in 0..=6 {
        assert_eq!(
            store
                .change(DefaultChange::Width { value: width })
                .unwrap()
                .curve_width,
            width
        );
    }
    store
        .change(DefaultChange::VectorStyle { value: 3 })
        .unwrap();
    let reopened = ResultPreferences::new(UserSettings::read(&path));
    assert_eq!(
        reopened.current(),
        ResultDefaults {
            curve_width: 6,
            vector_style: 3
        }
    );
    assert_eq!(
        UserSettings::read(&path).get("Owned.Other"),
        Some("retained")
    );
    assert!(store.change(DefaultChange::Width { value: 7 }).is_err());
    assert!(
        store
            .change(DefaultChange::VectorStyle { value: 0 })
            .is_err()
    );
    assert_eq!(store.current(), reopened.current());
    std::fs::remove_file(path).unwrap();
}

#[test]
fn curve_validation_keeps_all_presentation_values_and_names_unresolved_bindings() {
    let original = CurvePresentation {
        title: "Edited".into(),
        color: Some("#123abc".into()),
        line_style: PenStyle::DashDotDot,
        line_width: 6,
        visible: false,
        range_offset: None,
        selected_channels: Vec::new(),
        bus: None,
        markers: None,
        shift: None,
    };
    assert_eq!(original.clone().validated().unwrap(), original);
    let mut bad = original.clone();
    bad.color = Some("red".into());
    assert!(bad.validated().unwrap_err().contains("color"));
    let mut bad = original.clone();
    bad.range_offset = Some("1m".into());
    assert!(bad.validated().unwrap_err().contains("Range-offset"));
    let mut bad = original.clone();
    bad.selected_channels.push("A".into());
    assert!(bad.validated().unwrap_err().contains("Channel binding"));
    let mut bad = original;
    bad.line_width = 7;
    assert!(bad.validated().unwrap_err().contains("width"));
    let invalid = serde_json::json!({"title":"x", "color":null, "lineStyle":"invented", "lineWidth":1, "visible":true, "rangeOffset":null, "selectedChannels":[]});
    assert!(serde_json::from_value::<CurvePresentation>(invalid).is_err());
}

#[test]
fn line_and_circle_keep_separate_validated_pens_across_reopen() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("drawing-pens-{}.json", std::process::id()));
    let mut store = ResultPreferences::new(UserSettings::read(&path));
    let line = DrawingPen {
        color: Some("#239ab4".into()),
        line_width: 5,
        line_style: PenStyle::Dot,
    };
    let circle = DrawingPen {
        color: None,
        line_width: 0,
        line_style: PenStyle::Dash,
    };
    assert_eq!(store.drawing_pen(DrawingKind::Line), DrawingPen::default());
    assert_eq!(
        store.drawing_pen(DrawingKind::Circle),
        DrawingPen::default()
    );
    assert_eq!(
        store
            .change_drawing_pen(DrawingKind::Line, line.clone())
            .unwrap(),
        line
    );
    assert_eq!(
        store.drawing_pen(DrawingKind::Circle),
        DrawingPen::default()
    );
    store
        .change_drawing_pen(DrawingKind::Circle, circle.clone())
        .unwrap();

    let bad = DrawingPen {
        color: Some("#12".into()),
        ..circle
    };
    assert!(
        store
            .change_drawing_pen(DrawingKind::Circle, bad)
            .unwrap_err()
            .contains("color")
    );
    let reopened = ResultPreferences::new(UserSettings::read(&path));
    assert_eq!(reopened.drawing_pen(DrawingKind::Line), line);
    assert_eq!(reopened.drawing_pen(DrawingKind::Circle), circle);
    std::fs::remove_file(path).unwrap();
}
