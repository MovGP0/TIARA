use super::*;

const fn resource_layout() -> AboutLayout {
    RESOURCE_LAYOUT
}

fn snapshot(dedication: &str) -> ActivationSnapshot {
    ActivationSnapshot {
        product_version: "16.0".to_owned(),
        version_option: "Demo".to_owned(),
        build_date: "Friday, 4 September 2026".to_owned(),
        current_year: 2026,
        dedication: dedication.to_owned(),
    }
}

#[test]
fn empty_dedication_formats_text_and_collapses_the_recovered_geometry() {
    let mut window = Window::new(resource_layout());

    window.on_activate(&snapshot(""));

    assert_eq!(window.version_text(), "Version 16.0 Demo (x64)");
    assert_eq!(
        window.build_date_text(),
        "Build date: Friday, 4 September 2026"
    );
    assert_eq!(
        window.copyright_text(),
        "Copyright 1993-2026 DesignSoft, Inc. All rights reserved."
    );
    assert_eq!(
        window.layout(),
        AboutLayout {
            window_height: 292,
            main_panel_height: 242,
            copyright_panel_height: 42,
            ok_button_top: 257,
            dedication_top: 43,
            license_panel_height: 97,
            license_panel_visibility: Visibility::Visible,
            divider_visibility: Visibility::Hidden,
            dedication_visibility: Visibility::Hidden,
            copyright_panel_alignment: PanelAlignment::Bottom,
            copyright_text_wrapping: TextWrapping::NoWrap,
        }
    );
    assert_eq!(window.dedication_link(), None);
}

#[test]
fn dedication_normalizes_lines_and_styles_the_first_exact_web_address() {
    let mut window = Window::new(resource_layout());

    window.on_activate(&snapshot("Visit www.example.test now\nThank you"));

    assert_eq!(
        window.dedication_text(),
        "Visit www.example.test now\r\nThank you"
    );
    assert_eq!(window.layout(), resource_layout());
    assert_eq!(
        window.dedication_link(),
        Some(&DedicationLink {
            target: "www.example.test".to_owned(),
            start: 6,
            length: 16,
            color: Color::from_rgb8(0, 0, 255),
            underlined: true,
        })
    );
}

#[test]
fn link_detection_is_case_sensitive_and_stops_at_a_carriage_return() {
    let mut window = Window::new(resource_layout());

    window.on_activate(&snapshot("WWW.first\rwww.second\rthird"));

    assert_eq!(
        window.dedication_link().map(|link| link.target.as_str()),
        Some("www.second")
    );
}

#[test]
fn ok_message_requests_close_without_changing_activation_text() {
    let mut window = Window::new(resource_layout());
    window.on_activate(&snapshot("Dedicated"));
    let version = window.version_text().to_owned();

    drop(window.update(Message::OkPressed));

    assert!(window.close_requested());
    assert_eq!(window.version_text(), version);
}

#[test]
fn form_create_hides_the_license_panel_and_removes_its_height() {
    let mut window = Window::new(resource_layout());

    window.on_create();

    assert_eq!(
        window.layout(),
        AboutLayout {
            window_height: 258,
            main_panel_height: 208,
            copyright_panel_height: 105,
            ok_button_top: 223,
            dedication_top: 43,
            license_panel_height: 97,
            license_panel_visibility: Visibility::Hidden,
            divider_visibility: Visibility::Visible,
            dedication_visibility: Visibility::Visible,
            copyright_panel_alignment: PanelAlignment::Client,
            copyright_text_wrapping: TextWrapping::Wrap,
        }
    );
}

#[test]
fn dedication_mouse_move_uses_inclusive_link_bounds() {
    let mut window = Window::new(resource_layout());
    let link_hit_box = LinkHitBox {
        left: 10,
        top: 20,
        right: 30,
        bottom: 40,
    };

    drop(window.update(Message::DedicationMouseMoved {
        x: 30,
        y: 40,
        link_hit_box: Some(link_hit_box),
    }));

    assert!(window.dedication_link_hovered());
    assert_eq!(window.dedication_cursor(), DedicationCursor::Link);

    drop(window.update(Message::DedicationMouseMoved {
        x: 31,
        y: 40,
        link_hit_box: Some(link_hit_box),
    }));

    assert!(!window.dedication_link_hovered());
    assert_eq!(window.dedication_cursor(), DedicationCursor::Default);
}

#[test]
fn missing_link_bounds_clear_an_existing_hover_state() {
    let mut window = Window::new(resource_layout());
    window.dedication_mouse_moved(
        1,
        1,
        Some(LinkHitBox {
            left: 0,
            top: 0,
            right: 2,
            bottom: 2,
        }),
    );

    window.dedication_mouse_moved(1, 1, None);

    assert!(!window.dedication_link_hovered());
    assert_eq!(window.dedication_cursor(), DedicationCursor::Default);
}

#[test]
fn dedication_enter_redirects_focus_to_ok_without_changing_content() {
    let mut window = Window::new(resource_layout());
    window.on_activate(&snapshot("Dedicated"));
    let dedication = window.dedication_text().to_owned();
    let layout = window.layout();

    drop(window.update(Message::DedicationEntered));
    window.dedication_entered();

    assert_eq!(window.focus_target(), FocusTarget::OkButton);
    assert_eq!(window.dedication_text(), dedication);
    assert_eq!(window.layout(), layout);
    assert!(!window.close_requested());
}

#[test]
fn dedication_mouse_down_requires_both_link_and_hover_flags() {
    let mut window = Window::new(resource_layout());

    drop(window.update(Message::DedicationMouseDown));
    assert!(window.external_link_requests().is_empty());

    window.on_activate(&snapshot("Visit www.example.test now"));
    drop(window.update(Message::DedicationMouseDown));
    assert!(window.external_link_requests().is_empty());

    window.dedication_mouse_moved(
        1,
        1,
        Some(LinkHitBox {
            left: 0,
            top: 0,
            right: 2,
            bottom: 2,
        }),
    );
    drop(window.update(Message::DedicationMouseDown));

    assert_eq!(
        window.external_link_requests(),
        &["http://www.example.test".to_owned()]
    );
}

#[test]
fn every_qualified_mouse_down_queues_a_host_launch_request() {
    let mut window = Window::new(resource_layout());
    window.on_activate(&snapshot("www.example.test"));
    window.dedication_mouse_moved(
        0,
        0,
        Some(LinkHitBox {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        }),
    );

    window.dedication_mouse_down();
    window.dedication_mouse_down();

    assert_eq!(window.take_external_link_requests().len(), 2);
    assert!(window.external_link_requests().is_empty());
}
