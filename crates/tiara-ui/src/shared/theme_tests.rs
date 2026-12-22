use super::*;

#[test]
fn default_theme_matches_the_signex_visual_studio_code_identity() {
    let theme = CustomThemeFile::default();

    assert_eq!(theme.name, "VS Code Dark");
    assert_eq!(theme.tokens.accent, ThemeColor::rgb(0x00, 0x7A, 0xCC));
    assert_eq!(theme.iced_theme(), Theme::Dark);
}

#[test]
fn custom_theme_round_trips_through_the_signex_json_shape() {
    let expected = CustomThemeFile::default();
    let json = serde_json::to_string(&expected).expect("theme JSON");
    let actual = CustomThemeFile::from_json(&json).expect("parsed theme JSON");

    assert_eq!(actual, expected);
}
