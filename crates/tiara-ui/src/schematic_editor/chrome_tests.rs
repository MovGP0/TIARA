use super::*;

#[test]
fn menu_geometry_matches_the_signex_chrome_scale() {
    assert!((MENU_BAR_HEIGHT - 36.0).abs() < f32::EPSILON);
    assert!((MENU_LABEL_SIZE - 12.0).abs() < f32::EPSILON);
}

#[test]
fn toolbar_button_style_covers_every_iced_status() {
    let tokens = crate::shared::theme::CustomThemeFile::default().tokens;
    let theme = Theme::Dark;

    for status in [
        button::Status::Active,
        button::Status::Hovered,
        button::Status::Pressed,
        button::Status::Disabled,
    ] {
        let style = toolbar_button_style(tokens, &theme, status);
        let is_highlighted = matches!(status, button::Status::Hovered | button::Status::Pressed);

        assert_eq!(style.background.is_some(), is_highlighted);
        let expected_width = if is_highlighted { 1.0 } else { 0.0 };
        assert!((style.border.width - expected_width).abs() <= f32::EPSILON);
        assert_eq!(
            style.text_color,
            if status == button::Status::Disabled {
                tokens.text_secondary.iced()
            } else {
                tokens.text.iced()
            }
        );
    }
}

#[test]
fn category_button_style_covers_selection_and_every_iced_status() {
    let tokens = crate::shared::theme::CustomThemeFile::default().tokens;
    let theme = Theme::Dark;

    for is_selected in [false, true] {
        for status in [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ] {
            let style = category_button_style(tokens, is_selected, &theme, status);
            let has_background =
                is_selected || matches!(status, button::Status::Hovered | button::Status::Pressed);

            assert_eq!(style.background.is_some(), has_background);
            let expected_width = if is_selected { 1.0 } else { 0.0 };
            assert!((style.border.width - expected_width).abs() <= f32::EPSILON);
            assert_eq!(
                style.border.color,
                if is_selected {
                    tokens.accent.iced()
                } else {
                    Color::TRANSPARENT
                }
            );
            assert_eq!(
                style.text_color,
                if is_selected {
                    Color::WHITE
                } else {
                    tokens.text.iced()
                }
            );
        }
    }
}
