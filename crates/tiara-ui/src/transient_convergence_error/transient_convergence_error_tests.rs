use super::{DetailState, Message, SystemDialogIcon, Window};

#[test]
fn create_assigns_the_system_error_icon_role() {
    let window = Window::default();

    assert_eq!(window.icon, SystemDialogIcon::Error);
}

#[test]
fn view_builds_collapsed_and_expanded_error_details() {
    let mut window = Window::default();
    drop(window.view());
    window.expand_details();
    drop(window.view());
}

#[test]
fn expand_uses_current_panel_geometry_and_keeps_error_text() {
    let mut window = Window {
        error_message: "Error".to_owned(),
        details: "Details".to_owned(),
        detail_panel_top: 100,
        detail_panel_height: 200,
        ..Window::default()
    };

    window.update(Message::ShowMore);

    assert_eq!(window.detail_state, DetailState::Expanded);
    assert_eq!(window.client_height, 305);
    assert_eq!(window.error_message, "Error");
    assert_eq!(window.details, "Details");
}

#[test]
fn collapse_uses_current_panel_top_and_keeps_error_text() {
    let mut window = Window {
        error_message: "Error".to_owned(),
        details: "Details".to_owned(),
        detail_state: DetailState::Expanded,
        detail_panel_top: 100,
        client_height: 305,
        ..Window::default()
    };

    window.update(Message::ShowLess);

    assert_eq!(window.detail_state, DetailState::Collapsed);
    assert_eq!(window.client_height, 95);
    assert_eq!(window.error_message, "Error");
    assert_eq!(window.details, "Details");
}

#[test]
fn recovered_design_geometry_matches_both_documented_heights() {
    let mut window = Window::default();

    window.expand_details();
    assert_eq!(window.client_height, 256);
    window.collapse_details();
    assert_eq!(window.client_height, 88);
}
