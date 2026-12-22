use super::AxisFont;
use super::font_picker::select_with;
#[cfg(windows)]
use super::font_picker::windows::{complete, seed};

fn font() -> AxisFont {
    AxisFont {
        family: "Cambria Math".into(),
        size_points: 12,
        bold: true,
        italic: true,
        underline: false,
        strikeout: true,
        color: Some("#12aB3480".into()),
    }
}

#[test]
#[cfg(windows)]
fn native_seed_keeps_unicode_family_styles_alpha_and_point_size_at_each_display_dpi() {
    let mut original = font();
    original.family = "Owned 日本語".into();
    for (dpi, height) in [(96, -16), (120, -20), (144, -24), (192, -32)] {
        let input = seed(&original, "#556677", dpi).unwrap();
        let end = input
            .logfont
            .lfFaceName
            .iter()
            .position(|unit| *unit == 0)
            .unwrap();
        assert_eq!(
            String::from_utf16(&input.logfont.lfFaceName[..end]).unwrap(),
            original.family
        );
        assert_eq!(input.logfont.lfHeight, height);
        assert_eq!(input.logfont.lfWeight, 700);
        assert_eq!(input.logfont.lfItalic, 1);
        assert_eq!(input.logfont.lfUnderline, 0);
        assert_eq!(input.logfont.lfStrikeOut, 1);
        assert_eq!(input.rgb, 0x0034_ab12);
        assert_eq!(input.alpha, 128);
    }
    let before = original.clone();
    assert!(seed(&original, "#556677", 0).is_err());
    assert_eq!(original, before);
}

#[test]
#[cfg(windows)]
fn a_native_selection_changes_only_the_staged_font_and_preserves_exact_alpha() {
    let original = font();
    let input = seed(&original, "#556677", 96).unwrap();
    let mut chosen = input.logfont;
    chosen.lfWeight = 400;
    chosen.lfItalic = 0;
    chosen.lfUnderline = 1;
    chosen.lfStrikeOut = 0;
    chosen.lfFaceName.fill(0);
    for (unit, target) in "Arial".encode_utf16().zip(&mut chosen.lfFaceName) {
        *target = unit;
    }
    let selected = complete(&input, &chosen, 200, 0x00cc_8844).unwrap();
    assert_eq!(selected.family, "Arial");
    assert_eq!(selected.size_points, 20);
    assert!(!selected.bold && !selected.italic && selected.underline && !selected.strikeout);
    assert_eq!(selected.color.as_deref(), Some("#4488cc80"));
    assert_eq!(original, font());
}

#[test]
#[cfg(windows)]
fn native_color_round_trips_retain_all_alpha_bytes_and_theme_when_rgb_is_unchanged() {
    for alpha in 0..=255_u8 {
        let mut original = font();
        original.color = Some(format!("#123456{alpha:02X}"));
        let input = seed(&original, "#556677", 96).unwrap();
        assert_eq!(
            complete(&input, &input.logfont, 120, input.rgb).unwrap(),
            original
        );
        let changed = complete(&input, &input.logfont, 120, 0x00cc_8844).unwrap();
        let expected = if alpha == 255 {
            "#4488cc".into()
        } else {
            format!("#4488cc{alpha:02x}")
        };
        assert_eq!(changed.color, Some(expected));
    }
    let mut original = font();
    original.color = None;
    let input = seed(&original, "#556677", 96).unwrap();
    assert_eq!(input.rgb, 0x0077_6655);
    assert_eq!(
        complete(&input, &input.logfont, 120, input.rgb)
            .unwrap()
            .color,
        None
    );
    assert_eq!(
        complete(&input, &input.logfont, 120, 0x00cc_8844)
            .unwrap()
            .color
            .as_deref(),
        Some("#4488cc")
    );
}

#[test]
fn cancel_errors_and_invalid_native_results_leave_the_input_unchanged() {
    let original = font();
    let before = original.clone();
    let canceled = select_with(&original, "#556677", |current, color| {
        assert_eq!(current, &before);
        assert_eq!(color, "#556677");
        Ok(None)
    })
    .unwrap();
    assert!(canceled.is_none());
    assert_eq!(original, before);
    assert_eq!(
        select_with(&original, "#556677", |_, _| Err("Native error".into())).unwrap_err(),
        "Native error"
    );
    let mut invalid = font();
    invalid.size_points = 0;
    assert!(select_with(&original, "#556677", |_, _| Ok(Some(invalid))).is_err());
    assert_eq!(original, before);
}

#[test]
fn invalid_inputs_never_reach_the_native_adapter() {
    let mut original = font();
    original.color = Some("bad color".into());
    assert!(
        select_with(&original, "#556677", |_, _| panic!(
            "invalid input reached picker"
        ))
        .is_err()
    );
    original.color = None;
    assert!(
        select_with(&original, "bad theme", |_, _| panic!(
            "invalid theme reached picker"
        ))
        .is_err()
    );
    #[cfg(windows)]
    for family in ["A".repeat(32), "Bad\0Family".into()] {
        original.family = family;
        assert!(seed(&original, "#556677", 96).is_err());
    }
}

#[test]
#[cfg(windows)]
fn unrepresentable_native_sizes_weights_and_names_are_refused_without_rounding() {
    let input = seed(&font(), "#556677", 96).unwrap();
    for size in [0, 155, 1450, -10] {
        assert!(complete(&input, &input.logfont, size, input.rgb).is_err());
    }
    let mut chosen = input.logfont;
    chosen.lfWeight = 600;
    assert!(
        complete(&input, &chosen, 120, input.rgb)
            .unwrap_err()
            .contains("weight")
    );
    chosen.lfWeight = 400;
    chosen.lfFaceName.fill(65);
    assert!(complete(&input, &chosen, 120, input.rgb).is_err());
    chosen.lfFaceName.fill(0);
    chosen.lfFaceName[0] = 0xd800;
    assert!(complete(&input, &chosen, 120, input.rgb).is_err());
    assert!(complete(&input, &input.logfont, 120, 0xff00_0000).is_err());
}
