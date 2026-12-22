use super::*;

fn resource_layout() -> SplashLayout {
    SplashLayout {
        window_height: 180,
        frame_height: 153,
        dedication_panel_top: 74,
        separator_height: 8,
    }
}

fn snapshot(is_edison_edition: bool, dedication: &str) -> ActivationSnapshot {
    ActivationSnapshot {
        is_edison_edition,
        edison_subtitle: "Electricity and electronics learning environment".to_owned(),
        dedication: dedication.to_owned(),
        dedication_line_height: 17,
    }
}

#[test]
fn empty_dedication_collapses_the_window_to_the_separator() {
    let mut window = Window::new(resource_layout());

    window.on_activate(&snapshot(false, ""));

    assert_eq!(window.layout().window_height, 109);
    assert_eq!(window.layout().frame_height, 82);
    assert!(window.dedication_text().is_empty());
}

#[test]
fn dedication_normalizes_line_endings_and_adds_measured_height() {
    let mut window = Window::new(resource_layout());

    window.on_activate(&snapshot(false, "First\nSecond\rThird\r\nFourth"));

    assert_eq!(
        window.dedication_text(),
        "First\r\nSecond\r\nThird\r\nFourth"
    );
    assert_eq!(window.layout().window_height, 183);
    assert_eq!(window.layout().frame_height, 156);
}

#[test]
fn edison_edition_replaces_both_heading_labels() {
    let mut window = Window::new(resource_layout());

    window.on_activate(&snapshot(true, ""));

    assert_eq!(window.title_text(), "Edison");
    assert_eq!(
        window.subtitle_text(),
        "Electricity and electronics learning environment"
    );
}

#[test]
fn normal_edition_preserves_the_current_heading_labels() {
    let mut window = Window::new(resource_layout());
    window.on_activate(&snapshot(true, ""));

    window.on_activate(&snapshot(false, ""));

    assert_eq!(window.title_text(), "Edison");
    assert_eq!(
        window.subtitle_text(),
        "Electricity and electronics learning environment"
    );
}

#[test]
fn update_routes_activation_without_creating_follow_up_work() {
    let mut window = Window::new(resource_layout());

    let _task = window.update(Message::Activated(snapshot(false, "One line")));

    assert_eq!(window.layout().window_height, 132);
}

#[test]
fn create_formats_copyright_and_enables_three_second_timer() {
    let mut window = Window::new(resource_layout());

    window.on_create(2026);

    assert_eq!(
        window.copyright_text(),
        "Copyright 1993-2026 DesignSoft, Inc."
    );
    assert_eq!(window.timer_interval(), Some(Duration::from_secs(3)));
    assert!(window.is_visible());
}

#[test]
fn create_message_restarts_the_timer() {
    let mut window = Window::new(resource_layout());
    window.on_create(2025);
    window.on_timer_elapsed();

    let _task = window.update(Message::Created { current_year: 2026 });

    assert_eq!(
        window.copyright_text(),
        "Copyright 1993-2026 DesignSoft, Inc."
    );
    assert_eq!(window.timer_interval(), Some(Duration::from_secs(3)));
}

#[test]
fn elapsed_timer_hides_window_and_removes_subscription_state() {
    let mut window = Window::new(resource_layout());
    window.on_create(2026);

    let _task = window.update(Message::TimerElapsed);

    assert!(!window.is_visible());
    assert_eq!(window.timer_interval(), None);
}
