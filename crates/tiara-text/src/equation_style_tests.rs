use super::EquationFont;

#[test]
fn font_summary_lists_name_size_and_enabled_styles_only() {
    let font = EquationFont {
        family: "Cambria Math".to_owned(),
        size_points: 12,
        bold: true,
        underline: true,
        color_rgba: [255, 0, 0, 255],
        ..EquationFont::default()
    };

    assert_eq!(
        font.summary(),
        "Name: Cambria Math, Size: 12, Style: Bold, UnderLine"
    );
    assert!(!font.summary().contains("255"));
}
